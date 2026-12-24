//! Sandbox copies of gachamod, for testing a fresh start or a move from another manager without touching the real
//! setup. Owner: SYSTEM area (testing; docs/spec.md, "Testing").
//!
//! A copy started with `GACHAMOD_SANDBOX=<folder>` (or `--sandbox=<folder>`, which survives a start as administrator,
//! where Windows drops the environment) keeps its data in `<folder>/data` and sees only the fake installs fixtures.rs
//! lays out under `<folder>`: XXMI, community loaders, game folders, and the stand-ins for %APPDATA%,
//! %LOCALAPPDATA% and %USERPROFILE% (`env_dir`). Everything that reads a real install path asks here first (games.rs
//! detection, xxmi.rs, wine.rs, launch.rs, storage.rs), and changes that reach outside the folder are refused with a
//! clear line: starting a game, file associations, desktop shortcuts, starting as administrator. The copy skips the
//! single-instance check, so it runs beside the real one and never takes its place (src-tauri lib.rs).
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

/// The stand-in for a user folder variable: APPDATA, LOCALAPPDATA, USERPROFILE or HOME. In the real copy, the
/// variable itself. Code that reads other apps' files asks here instead of `std::env::var_os`.
pub fn env_dir(var: &str) -> Option<PathBuf> {
    let Some(r) = root() else { return std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from) };
    match var.to_ascii_uppercase().as_str() {
        "APPDATA" => Some(fixtures::roaming(&r)),
        "LOCALAPPDATA" => Some(fixtures::local(&r)),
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

/// What a sandbox folder was made from, kept in its `sandbox.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Made {
    pub root: PathBuf,
    /// "fresh", "from" (a manager's fake library) or "copy" (a copy of a real folder).
    pub kind: String,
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

fn finish(root: &Path, kind: &str, games: Vec<String>, manager: Option<String>, from: Option<PathBuf>, infos: &[FixtureInfo]) -> Result<Made> {
    std::fs::create_dir_all(root.join("data"))?;
    let made = Made { root: root.to_path_buf(), kind: kind.into(), games, manager, from, mods: infos.iter().map(|i| i.mods).sum(), made: chrono::Utc::now().timestamp_millis() };
    std::fs::write(root.join(NOTE), serde_json::to_string_pretty(&made).map_err(|e| Error::Invalid(e.to_string()))?)?;
    Ok(made)
}

/// A brand-new user: XXMI with an empty Mods folder for each of `games` (every XXMI game when empty), and their fake
/// game folders. No data yet, so the copy opens on its first-start page.
pub fn make_fresh(root: &Path, games: &[String]) -> Result<Made> {
    let list: Vec<String> = if games.is_empty() {
        crate::games::GAMES.iter().filter(|g| g.xxmi).map(|g| g.id.to_string()).collect()
    } else { games.to_vec() };
    let mut infos = Vec::new();
    for g in &list { infos.push(fixtures::build(root, g, None)?); }
    finish(root, "fresh", list, None, None, &infos)
}

/// Someone moving from `manager`: that manager's fake library for `game` (its first game when None).
pub fn make_from(root: &Path, manager: &str, game: Option<&str>) -> Result<Made> {
    let m = fixtures::managers().into_iter().find(|m| m.key == manager)
        .ok_or_else(|| Error::Invalid(format!("There's no fake library for {manager} yet")))?;
    let game = match game { Some(g) => g.to_string(), None => m.games.first().map(|g| g.to_string()).ok_or_else(|| Error::Invalid(format!("{} has no games in the fixtures", m.name)))? };
    let info = crate::progress::aside(0.0, 0.0, || fixtures::build(root, &game, Some(manager)))?;
    finish(root, "from", vec![game], Some(manager.into()), None, &[info])
}

/// A copy of a real folder (another manager's Mods folder, or a loader folder holding Mods) as `game`'s Mods folder
/// in a fresh fake install. The real folder is only read. A manager's links come along: one to a mod inside the folder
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
    info.mods = mod_folders(&info.mods_dir);
    finish(root, "copy", vec![game.into()], None, Some(src), &[info])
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

    #[test]
    fn a_sandbox_returns_no_real_path() {
        let root = temp("paths");
        make_fresh(&root, &["zzz".into(), "gi".into()]).unwrap();
        with_root(&root, || {
            assert!(on());
            for var in ["APPDATA", "LOCALAPPDATA", "USERPROFILE", "HOME"] { assert!(env_dir(var).unwrap().starts_with(&root), "{var}"); }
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
        });
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_sandbox_refuses_what_reaches_outside() {
        let root = temp("refuse");
        make_fresh(&root, &["zzz".into()]).unwrap();
        let db = crate::db::Db::memory().unwrap();
        with_root(&root, || {
            let found = crate::games::discover(None);
            crate::games::apply(&db, &found).unwrap();
            assert_eq!(crate::launch::plan(&db, "zzz", false).unwrap_err().to_string(), NO_PLAY);
            assert_eq!(crate::xxmi::launch(None, "ZZMI").unwrap_err().to_string(), NO_PLAY);
            assert_eq!(crate::devtools::set_always_admin(true).unwrap_err().to_string(), NO_ADMIN);
            assert_eq!(crate::devtools::restart_elevated(0).unwrap_err().to_string(), NO_ADMIN);
        });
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
