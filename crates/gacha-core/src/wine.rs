//! Windows programs on Linux. The games, XXMI Launcher and 3DMigoto are Windows programs, so on Linux they run in a
//! Wine or Proton prefix: a folder with `drive_c` in it that stands for a Windows PC. This module finds those
//! prefixes (Steam's `steamapps/compatdata/<app>/pfx`, Lutris, Heroic, Bottles, the anime game launchers, `~/.wine`),
//! turns the Windows paths those programs write (`C:\XXMI\ZZMI`, `Z:\home\deck\Games`) into Linux paths and back,
//! and works out the command that starts a Windows exe in its prefix. Owner: SYSTEM. docs/linux.md has the plan.
//!
//! Everything that only reads its arguments is built on every system, so its tests run on Windows too.
use crate::error::{Error, Result};
use std::path::{Path, PathBuf};

// ── paths ──

/// The prefix a path is in: the folder that holds the `drive_c` the path goes through.
pub fn prefix_of(path: &Path) -> Option<PathBuf> {
    path.ancestors().find(|a| a.file_name().is_some_and(|n| n == "drive_c")).and_then(|d| d.parent()).map(Path::to_path_buf)
}

/// `base` with `parts` added, taking each part's spelling from the disk when a folder there has the same name in
/// another case (Wine finds `Program Files` when asked for `program files`; Linux doesn't).
fn join_ci(base: &Path, parts: &[&str]) -> PathBuf {
    let mut at = base.to_path_buf();
    for part in parts {
        let plain = at.join(part);
        if plain.exists() { at = plain; continue; }
        let same = std::fs::read_dir(&at).ok().and_then(|rd| {
            rd.flatten().map(|e| e.file_name()).find(|n| n.to_string_lossy().eq_ignore_ascii_case(part))
        });
        at = match same { Some(n) => at.join(n), None => plain };
    }
    at
}

/// A path as a Windows program wrote it, as a Linux path. `Z:` is Linux's `/`, `C:` is the prefix's `drive_c`, and
/// another drive is the prefix's link for it (`dosdevices/d:`). None for a relative path, or a `C:` path with no
/// prefix to look in. A path that is a Linux one already comes back as it is.
pub fn to_host(win: &str, prefix: Option<&Path>) -> Option<PathBuf> {
    let w = win.trim().trim_start_matches(r"\\?\");
    if w.starts_with('/') { return Some(PathBuf::from(w)); }
    let mut chars = w.chars();
    let drive = chars.next().filter(char::is_ascii_alphabetic)?.to_ascii_lowercase();
    if chars.next() != Some(':') { return None; }
    let rest = &w[2..];
    if !rest.is_empty() && !rest.starts_with(['\\', '/']) { return None; }
    let parts: Vec<&str> = rest.split(['\\', '/']).filter(|p| !p.is_empty() && *p != ".").collect();
    let base = match drive {
        'z' => PathBuf::from("/"),
        'c' => prefix?.join("drive_c"),
        d => prefix?.join("dosdevices").join(format!("{d}:")),
    };
    Some(join_ci(&base, &parts))
}

/// A Linux path as a Windows program in `prefix` sees it: `C:\...` when it is inside the prefix's `drive_c`, else
/// `Z:\...`, which Wine maps to `/`.
pub fn to_windows(host: &Path, prefix: Option<&Path>) -> String {
    let text = |p: &Path| p.components().filter_map(|c| match c {
        std::path::Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
        _ => None,
    }).collect::<Vec<_>>().join("\\");
    if let Some(inside) = prefix.map(|p| p.join("drive_c")).and_then(|c| host.strip_prefix(c).ok().map(Path::to_path_buf)) {
        return format!("C:\\{}", text(&inside));
    }
    format!("Z:\\{}", text(host))
}

/// A folder from a Windows program's settings file, as a path on this system. `near` is a file or folder of that
/// program, which says which prefix it runs in. On Windows the text is the path, when it is a full one.
pub fn from_config(text: &str, near: &Path) -> Option<PathBuf> {
    if cfg!(windows) { return Some(PathBuf::from(text)).filter(|p| p.is_absolute()); }
    to_host(text, prefix_of(near).as_deref())
}

/// A path on this system as text for a Windows program's settings file (the opposite of `from_config`).
pub fn for_config(path: &Path, near: &Path) -> String {
    if cfg!(windows) { return path.to_string_lossy().into_owned(); }
    to_windows(path, prefix_of(near).as_deref())
}

/// `root` with a relative Windows or Linux path added (`Core\ZZMI` is two folders on Linux too).
pub fn join_rel(root: &Path, rel: &str) -> PathBuf {
    rel.split(['\\', '/']).filter(|p| !p.is_empty() && *p != ".").fold(root.to_path_buf(), |at, p| at.join(p))
}

// ── where things are ──

/// The user's home folder.
pub fn home() -> Option<PathBuf> {
    // a sandbox copy (sandbox.rs) has its own stand-in for the home folder
    if crate::sandbox::on() { return crate::sandbox::env_dir("HOME"); }
    std::env::var_os("HOME").filter(|h| !h.is_empty()).map(PathBuf::from)
}

fn push_new(list: &mut Vec<PathBuf>, p: PathBuf) {
    let real = std::fs::canonicalize(&p).unwrap_or(p);
    if !list.contains(&real) { list.push(real); }
}

/// Steam's own folders under `home` that exist: the usual install, the old `~/.steam` links, flatpak and snap.
pub fn steam_roots(home: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for rel in [".local/share/Steam", ".steam/steam", ".steam/root", ".var/app/com.valvesoftware.Steam/.local/share/Steam",
        ".var/app/com.valvesoftware.Steam/data/Steam", "snap/steam/common/.local/share/Steam"] {
        let p = home.join(rel);
        if p.join("steamapps").is_dir() { push_new(&mut out, p); }
    }
    out
}

/// Every Steam library: Steam's folders and the ones in their `libraryfolders.vdf`.
pub fn steam_libraries(home: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for root in steam_roots(home) {
        let listed = std::fs::read_to_string(root.join("steamapps").join("libraryfolders.vdf")).map(|t| crate::games::parse_vdf_paths(&t)).unwrap_or_default();
        push_new(&mut out, root);
        for lib in listed { if lib.join("steamapps").is_dir() { push_new(&mut out, lib); } }
    }
    out
}

/// The anime game launchers' data folders (each has a `config.json`, and by default its prefix beside it).
fn anime_launcher_dirs(home: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for name in ["anime-game-launcher", "honkers-railway-launcher", "sleepy-launcher", "honkers-launcher", "wavey-launcher", "anime-borb-launcher"] {
        for p in [home.join(".local/share").join(name), home.join(".var/app").join(format!("moe.launcher.{name}")).join("data").join(name)] {
            if p.is_dir() { push_new(&mut out, p); }
        }
    }
    out
}

/// Text values under `key` anywhere in a JSON file, a few levels down ("prefix" in a launcher's config.json).
fn json_texts(v: &serde_json::Value, key: &str, depth: u8, out: &mut Vec<String>) {
    let Some(map) = v.as_object() else { return };
    for (k, val) in map {
        match val {
            serde_json::Value::String(s) if k == key && !s.trim().is_empty() => out.push(s.clone()),
            serde_json::Value::Object(inner) if k == key => out.extend(inner.values().filter_map(|x| x.as_str()).filter(|s| !s.trim().is_empty()).map(String::from)),
            _ => {}
        }
        if depth > 0 { json_texts(val, key, depth - 1, out); }
    }
}

/// Folders an anime game launcher's config.json names under `key` ("prefix": its Wine prefix; "path": its game
/// folders, one per server).
fn anime_launcher_paths(home: &Path, key: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for dir in anime_launcher_dirs(home) {
        let Some(v) = std::fs::read_to_string(dir.join("config.json")).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) else { continue };
        let mut texts = Vec::new();
        json_texts(&v["game"], key, 2, &mut texts);
        for t in texts { let p = PathBuf::from(t); if p.is_absolute() && p.is_dir() { push_new(&mut out, p); } }
    }
    out
}

/// Folders with a `drive_c` under `dir`, at most `depth` levels down. A prefix isn't looked into.
fn prefixes_under(dir: &Path, depth: u8, out: &mut Vec<PathBuf>) {
    if dir.join("drive_c").is_dir() { push_new(out, dir.to_path_buf()); return; }
    if depth == 0 || out.len() > 400 { return; }
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if e.file_type().is_ok_and(|t| t.is_dir()) { prefixes_under(&e.path(), depth - 1, out); }
    }
}

/// Every Wine or Proton prefix found under `home`, Steam's first. `extra` are prefixes known some other way (the one
/// XXMI was picked in, `$WINEPREFIX`), which go first of all.
pub fn prefixes_in(home: &Path, extra: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for p in extra { if p.join("drive_c").is_dir() { push_new(&mut out, p.clone()); } }
    for lib in steam_libraries(home) { prefixes_under(&lib.join("steamapps").join("compatdata"), 2, &mut out); }
    for dir in anime_launcher_dirs(home) { prefixes_under(&dir, 2, &mut out); }
    for p in anime_launcher_paths(home, "prefix") { prefixes_under(&p, 0, &mut out); }
    // Lutris and Heroic keep theirs under ~/Games by default, Bottles in its own data folder
    for rel in ["Games", ".local/share/bottles/bottles", ".var/app/com.usebottles.bottles/data/bottles/bottles", ".local/share/lutris/runners", "Faugus"] {
        prefixes_under(&home.join(rel), 4, &mut out);
    }
    prefixes_under(&home.join(".wine"), 0, &mut out);
    out
}

/// Every prefix on this PC. Empty on Windows. Looked for again after five seconds: one pass of game detection asks
/// many times, and each search walks the home folder's game folders.
pub fn prefixes() -> Vec<PathBuf> {
    if cfg!(windows) || crate::sandbox::on() { return Vec::new(); }
    static FOUND: std::sync::Mutex<Option<(std::time::Instant, Vec<PathBuf>)>> = std::sync::Mutex::new(None);
    let mut found = FOUND.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, list)) = found.as_ref() { if at.elapsed() < std::time::Duration::from_secs(5) { return list.clone(); } }
    let Some(home) = home() else { return Vec::new() };
    let extra: Vec<PathBuf> = std::env::var_os("WINEPREFIX").map(PathBuf::from).into_iter().collect();
    let list = prefixes_in(&home, &extra);
    *found = Some((std::time::Instant::now(), list.clone()));
    list
}

/// The Roaming folders of every Windows user in a prefix (`drive_c/users/<name>/AppData/Roaming`), where Windows
/// programs keep their settings.
pub fn roaming_in(prefix: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(prefix.join("drive_c").join("users")).into_iter().flatten().flatten()
        .map(|e| join_ci(&e.path(), &["AppData", "Roaming"])).filter(|p| p.is_dir()).collect()
}

/// Where Windows programs keep their settings, with the prefix each is in: `%APPDATA%` on Windows, every prefix's
/// Roaming folders on Linux.
pub fn roaming_dirs() -> Vec<(PathBuf, Option<PathBuf>)> {
    if crate::sandbox::on() { return crate::sandbox::env_dir("APPDATA").map(|a| (a, None)).into_iter().collect(); }
    if cfg!(windows) { return std::env::var_os("APPDATA").map(|a| (PathBuf::from(a), None)).into_iter().collect(); }
    prefixes().into_iter().flat_map(|p| roaming_in(&p).into_iter().map(move |r| (r, Some(p.clone())))).collect()
}

/// Game folders the anime game launchers installed (they keep the game outside the prefix).
pub fn anime_launcher_games() -> Vec<PathBuf> {
    if cfg!(windows) || crate::sandbox::on() { return Vec::new(); }
    home().map(|h| anime_launcher_paths(&h, "path")).unwrap_or_default()
}

/// Folders that hold XXMI Launcher under `home`: in a prefix where its installer or a guide puts it, or a plain
/// folder in the home folder. `holds` says whether a folder is XXMI's.
pub fn xxmi_roots_in(home: &Path, prefixes: &[PathBuf], holds: &dyn Fn(&Path) -> bool) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut add = |p: PathBuf| { if holds(&p) { push_new(&mut out, p); } };
    for prefix in prefixes {
        for roaming in roaming_in(prefix) { add(roaming.join("XXMI Launcher")); }
        let c = prefix.join("drive_c");
        for e in std::fs::read_dir(&c).into_iter().flatten().flatten() { add(e.path()); }
        for rel in ["Program Files/XXMI Launcher", "Games/XXMI Launcher", "Games/XXMI"] { add(c.join(rel)); }
    }
    for rel in ["XXMI Launcher", "XXMI", "Games/XXMI Launcher", "Games/XXMI", ".local/share/XXMI Launcher", "Documents/XXMI Launcher", "Desktop/XXMI Launcher"] {
        add(home.join(rel));
    }
    out
}

// ── starting a Windows program ──

/// A command: the program, its arguments and what to add to the environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run { pub program: PathBuf, pub args: Vec<String>, pub env: Vec<(String, String)> }

/// What is known about where a Windows exe runs.
#[derive(Debug, Clone, Default)]
pub struct Runner {
    /// The user's own start command (setting "linux.runner"), e.g. `umu-run` or `WINEPREFIX=~/games/pfx wine`.
    pub custom: Option<String>,
    /// The prefix the exe runs in.
    pub prefix: Option<PathBuf>,
    /// For a prefix Steam made: Steam's folder, the app's compatdata folder (the prefix's parent) and its app id.
    pub steam: Option<(PathBuf, PathBuf, String)>,
    /// The Proton that prefix uses (the folder with the `proton` script).
    pub proton: Option<PathBuf>,
    pub umu: Option<PathBuf>,
    pub wine: Option<PathBuf>,
}

/// The setting that holds the user's own start command.
pub const RUNNER_SETTING: &str = "linux.runner";

/// What `command` says when nothing can run a Windows program.
pub const NO_RUNNER: &str = "gachamod found no Wine or Proton to start this with. Set a start command in Settings";

/// The command that starts `exe` with `args`. In order: the user's own command, the Proton of a Steam prefix
/// (through umu-run when it's installed, else Proton's own script), Wine, then umu-run with its own Proton.
pub fn command(exe: &Path, args: &[String], r: &Runner) -> Result<Run> {
    let exe_text = exe.to_string_lossy().into_owned();
    let with_exe = |first: &[&str]| first.iter().map(|s| s.to_string()).chain([exe_text.clone()]).chain(args.iter().cloned()).collect::<Vec<_>>();
    let prefix_env = || r.prefix.iter().map(|p| ("WINEPREFIX".to_string(), p.to_string_lossy().into_owned())).collect::<Vec<_>>();
    if let Some(custom) = r.custom.as_deref().map(str::trim).filter(|c| !c.is_empty()) {
        // the shell reads the user's words (so `VAR=x wine` works); the exe and its arguments go in as "$@", unread
        return Ok(Run { program: "sh".into(), args: with_exe(&["-c", &format!("{custom} \"$@\""), "sh"]), env: prefix_env() });
    }
    if let (Some((steam, compat, app)), Some(proton)) = (&r.steam, &r.proton) {
        if let Some(umu) = &r.umu {
            let mut env = prefix_env();
            env.push(("PROTONPATH".into(), proton.to_string_lossy().into_owned()));
            env.push(("GAMEID".into(), format!("umu-{app}")));
            return Ok(Run { program: umu.clone(), args: with_exe(&[]), env });
        }
        let mut env = vec![
            ("STEAM_COMPAT_DATA_PATH".to_string(), compat.to_string_lossy().into_owned()),
            ("STEAM_COMPAT_CLIENT_INSTALL_PATH".to_string(), steam.to_string_lossy().into_owned()),
        ];
        // a game Steam sells checks these; a prefix made for a shortcut has an id Steam's client doesn't know
        if app.len() < 10 { for k in ["SteamAppId", "SteamGameId"] { env.push((k.into(), app.clone())); } }
        return Ok(Run { program: proton.join("proton"), args: with_exe(&["run"]), env });
    }
    if let Some(wine) = &r.wine { return Ok(Run { program: wine.clone(), args: with_exe(&[]), env: prefix_env() }); }
    if let Some(umu) = &r.umu {
        let mut env = prefix_env();
        env.push(("GAMEID".into(), "0".into()));
        return Ok(Run { program: umu.clone(), args: with_exe(&[]), env });
    }
    Err(Error::NotSetUp(NO_RUNNER.into()))
}

/// A program on PATH.
pub fn on_path(name: &str) -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|paths| std::env::split_paths(&paths).map(|d| d.join(name)).find(|p| p.is_file()))
}

/// The Steam folder, compatdata folder and app id of a prefix Steam made (`<library>/steamapps/compatdata/<id>/pfx`).
pub fn steam_prefix(prefix: &Path, steam_roots: &[PathBuf]) -> Option<(PathBuf, PathBuf, String)> {
    let compat = prefix.parent()?;
    let app = compat.file_name()?.to_string_lossy().into_owned();
    let data = compat.parent()?;
    if data.file_name()? != "compatdata" || !app.chars().all(|c| c.is_ascii_digit()) { return None; }
    let library = data.parent()?.parent()?;
    let steam = steam_roots.iter().find(|r| r.as_path() == library).or(steam_roots.first()).cloned().unwrap_or_else(|| library.to_path_buf());
    Some((steam, compat.to_path_buf(), app))
}

/// The Proton a Steam prefix was made with, from the `config_info` Steam writes beside it: its lines are folders
/// inside that Proton (`.../Proton 9.0/files/share/fonts/`).
pub fn proton_from_info(info: &str) -> Option<PathBuf> {
    info.lines().map(str::trim).filter(|l| l.starts_with('/')).find_map(|l| {
        let cut = l.find("/files/").or_else(|| l.find("/dist/"))?;
        Some(PathBuf::from(&l[..cut]))
    })
}

/// The newest Proton Steam has: its own under a library's `steamapps/common`, or one added to `compatibilitytools.d`.
fn newest_proton(steam_roots: &[PathBuf], libraries: &[PathBuf]) -> Option<PathBuf> {
    let dirs = libraries.iter().map(|l| l.join("steamapps").join("common")).chain(steam_roots.iter().map(|r| r.join("compatibilitytools.d")));
    dirs.flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten())
        .map(|e| e.path()).filter(|p| p.join("proton").is_file())
        .max_by_key(|p| std::fs::metadata(p.join("proton")).and_then(|m| m.modified()).ok())
}

// The user's own start command. The app sets it at start and whenever the setting changes, so starting a program
// needs no database.
static CUSTOM: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// Remember the user's own start command (setting `RUNNER_SETTING`); None or blank goes back to finding one.
pub fn set_custom_runner(command: Option<String>) {
    if let Ok(mut c) = CUSTOM.lock() { *c = command.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()); }
}

/// The prefix Steam made for an app (`<library>/steamapps/compatdata/<app>/pfx`).
pub fn app_prefix(app: u32) -> Option<PathBuf> {
    let home = home()?;
    steam_libraries(&home).into_iter().map(|l| l.join("steamapps").join("compatdata").join(app.to_string()).join("pfx")).find(|p| p.join("drive_c").is_dir())
}

/// What this PC has to run `exe` with. `near`: a prefix, or a folder in one, to use when the exe is outside any
/// (the prefix Steam made for the game).
pub fn runner_for(exe: &Path, near: Option<&Path>, custom: Option<String>) -> Runner {
    let home = home().unwrap_or_default();
    let roots = steam_roots(&home);
    let near_prefix = |n: &Path| if n.join("drive_c").is_dir() { Some(n.to_path_buf()) } else { prefix_of(n) };
    let prefix = prefix_of(exe).or_else(|| near.and_then(near_prefix))
        .or_else(|| std::env::var_os("WINEPREFIX").map(PathBuf::from).filter(|p| p.join("drive_c").is_dir()));
    let steam = prefix.as_deref().and_then(|p| steam_prefix(p, &roots));
    let proton = steam.as_ref().and_then(|(_, compat, _)| {
        std::fs::read_to_string(compat.join("config_info")).ok().and_then(|t| proton_from_info(&t)).filter(|p| p.join("proton").is_file())
            .or_else(|| newest_proton(&roots, &steam_libraries(&home)))
    });
    Runner { custom, prefix, steam, proton, umu: on_path("umu-run"), wine: on_path("wine") }
}

/// Start a Windows exe in its prefix, in `dir`, and leave it running.
pub fn start(exe: &Path, args: &[String], dir: &Path, near: Option<&Path>) -> Result<()> {
    let custom = CUSTOM.lock().ok().and_then(|c| c.clone());
    let run = command(exe, args, &runner_for(exe, near, custom))?;
    crate::logs::info(format!("starting {} with {}", exe.display(), run.program.display()));
    std::process::Command::new(&run.program).args(&run.args).envs(run.env.iter().map(|(k, v)| (k, v))).current_dir(dir)
        .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null())
        .spawn().map_err(|e| Error::detailed(Error::Invalid(format!("{} couldn't be started", run.program.display())), e))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(list: &[&str]) -> Vec<String> { list.iter().map(|x| x.to_string()).collect() }

    // these two join Linux paths, which Windows reads differently (`d:` there is a drive)
    #[cfg(not(windows))]
    #[test]
    fn windows_paths_become_linux_ones_and_back() {
        let pfx = Path::new("/home/deck/.local/share/Steam/steamapps/compatdata/4162040/pfx");
        assert_eq!(to_host(r"Z:\home\deck\Games\ZZZ", None), Some(PathBuf::from("/home/deck/Games/ZZZ")));
        assert_eq!(to_host("z:/home/deck/Games/ZZZ/", Some(pfx)), Some(PathBuf::from("/home/deck/Games/ZZZ")));
        assert_eq!(to_host(r"C:\XXMI\ZZMI", Some(pfx)), Some(pfx.join("drive_c/XXMI/ZZMI")));
        assert_eq!(to_host(r"\\?\C:\XXMI", Some(pfx)), Some(pfx.join("drive_c/XXMI")));
        assert_eq!(to_host(r"D:\Games", Some(pfx)), Some(pfx.join("dosdevices/d:/Games")));
        assert_eq!(to_host("/home/deck/Games", None), Some(PathBuf::from("/home/deck/Games")));
        assert_eq!(to_host(r"C:\XXMI", None), None, "no prefix to look in");
        assert_eq!(to_host(r"ZZMI\Mods", Some(pfx)), None, "a relative path");
        assert_eq!(to_host("C:relative", Some(pfx)), None);

        assert_eq!(to_windows(&pfx.join("drive_c/XXMI/ZZMI"), Some(pfx)), r"C:\XXMI\ZZMI");
        assert_eq!(to_windows(Path::new("/home/deck/Games/Zenless Zone Zero"), Some(pfx)), r"Z:\home\deck\Games\Zenless Zone Zero");
        assert_eq!(to_windows(Path::new("/mnt/games"), None), r"Z:\mnt\games");
    }

    #[test]
    fn finds_the_prefix_a_path_is_in() {
        let exe = Path::new("/home/a/Games/zzz/drive_c/XXMI Launcher/Resources/Bin/XXMI Launcher.exe");
        assert_eq!(prefix_of(exe), Some(PathBuf::from("/home/a/Games/zzz")));
        assert_eq!(prefix_of(Path::new("/home/a/XXMI Launcher")), None);
        assert_eq!(join_rel(Path::new("/x"), r"Core\ZZMI/main.ini"), PathBuf::from("/x/Core/ZZMI/main.ini"));
    }

    #[cfg(not(windows))]
    #[test]
    fn a_folder_in_another_case_is_found() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("drive_c/Program Files/XXMI Launcher")).unwrap();
        let got = to_host(r"c:\program files\xxmi launcher\ZZMI", Some(tmp.path())).unwrap();
        assert_eq!(got, tmp.path().join("drive_c/Program Files/XXMI Launcher/ZZMI"), "found parts take the disk's spelling");
    }

    #[cfg(not(windows))]
    #[test]
    fn xxmis_folders_are_read_through_its_prefix() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("pfx/drive_c/XXMI Launcher");
        let game = tmp.path().join("games/ZenlessZoneZero Game");
        std::fs::create_dir_all(root.join("ZZMI")).unwrap();
        std::fs::create_dir_all(&game).unwrap();
        let as_z = format!("Z:{}", game.to_string_lossy().replace('/', "\\"));
        let cfg = serde_json::json!({
            "Launcher": { "enabled_importers": ["ZZMI", "GIMI"] },
            "Importers": {
                "ZZMI": { "Importer": { "importer_folder": "c:\\xxmi launcher\\ZZMI\\", "game_folder": as_z } },
                "GIMI": { "Importer": { "importer_folder": "GIMI/", "game_folder": "" } },
            },
        });
        let st = crate::xxmi::status_from(&root, &cfg);
        let of = |code: &str| st.importers.iter().find(|i| i.code == code).unwrap().clone();
        assert_eq!(of("ZZMI").importer_dir.map(PathBuf::from), Some(root.join("ZZMI")));
        assert_eq!(of("ZZMI").game_folder.map(PathBuf::from), Some(game.clone()));
        assert_eq!(of("GIMI").importer_dir.map(PathBuf::from), Some(root.join("GIMI")));
        // and what gachamod writes back for XXMI to read
        assert_eq!(for_config(&game, &root), as_z);
        assert_eq!(for_config(&root.join("ZZMI"), &root), "C:\\XXMI Launcher\\ZZMI");
    }

    #[test]
    fn finds_prefixes_and_xxmi_in_them() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let steam = home.join(".local/share/Steam");
        let pfx = steam.join("steamapps/compatdata/4162040/pfx");
        std::fs::create_dir_all(pfx.join("drive_c/users/steamuser/AppData/Roaming/XXMI Launcher/Resources/Bin")).unwrap();
        std::fs::create_dir_all(pfx.join("drive_c/XXMI")).unwrap();
        std::fs::write(pfx.join("drive_c/XXMI/XXMI Launcher Config.json"), "{}").unwrap();
        // a second library, listed in the first one's libraryfolders.vdf
        let lib = home.join("sd/SteamLibrary");
        std::fs::create_dir_all(lib.join("steamapps/compatdata/3513350/pfx/drive_c")).unwrap();
        std::fs::write(steam.join("steamapps/libraryfolders.vdf"), format!("\"libraryfolders\"\n{{\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n", lib.to_string_lossy().replace('\\', "\\\\"))).unwrap();
        std::fs::create_dir_all(home.join("Games/genshin/drive_c")).unwrap();
        std::fs::create_dir_all(home.join(".wine/drive_c")).unwrap();
        std::fs::create_dir_all(home.join("XXMI Launcher")).unwrap();
        std::fs::write(home.join("XXMI Launcher/XXMI Launcher Config.json"), "{}").unwrap();

        let real = |p: PathBuf| std::fs::canonicalize(p).unwrap();
        let found = prefixes_in(home, &[]);
        assert_eq!(found, vec![real(pfx.clone()), real(lib.join("steamapps/compatdata/3513350/pfx")), real(home.join("Games/genshin")), real(home.join(".wine"))]);
        assert_eq!(roaming_in(&pfx), vec![pfx.join("drive_c/users/steamuser/AppData/Roaming")]);

        let holds = |p: &Path| p.join("XXMI Launcher Config.json").is_file();
        assert_eq!(xxmi_roots_in(home, &found, &holds), vec![real(pfx.join("drive_c/XXMI")), real(home.join("XXMI Launcher"))]);
    }

    #[test]
    fn reads_an_anime_launchers_folders() {
        let v: serde_json::Value = serde_json::from_str(r#"{"launcher":{"language":"en-us"},"game":{"path":{"global":"/g/Genshin Impact","china":""},"wine":{"prefix":"/g/prefix","builds":"/g/runners"}}}"#).unwrap();
        let mut got = Vec::new();
        json_texts(&v["game"], "path", 2, &mut got);
        assert_eq!(got, ["/g/Genshin Impact"]);
        got.clear();
        json_texts(&v["game"], "prefix", 2, &mut got);
        assert_eq!(got, ["/g/prefix"]);
    }

    #[test]
    fn picks_the_command_for_what_is_installed() {
        let exe = Path::new("/p/pfx/drive_c/XXMI/Resources/Bin/XXMI Launcher.exe");
        let args = s(&["--nogui", "--xxmi", "ZZMI"]);
        let steam = Some((PathBuf::from("/s"), PathBuf::from("/s/steamapps/compatdata/4162040"), "4162040".to_string()));
        let base = Runner { prefix: Some("/p/pfx".into()), ..Default::default() };

        // nothing to run it with
        assert!(matches!(command(exe, &args, &base), Err(Error::NotSetUp(_))));

        // the user's own command wins, and the shell never reads the exe's path
        let custom = Runner { custom: Some("MANGOHUD=1 umu-run".into()), wine: Some("/usr/bin/wine".into()), ..base.clone() };
        let run = command(exe, &args, &custom).unwrap();
        assert_eq!(run.program, PathBuf::from("sh"));
        assert_eq!(run.args, s(&["-c", "MANGOHUD=1 umu-run \"$@\"", "sh", "/p/pfx/drive_c/XXMI/Resources/Bin/XXMI Launcher.exe", "--nogui", "--xxmi", "ZZMI"]));
        assert_eq!(run.env, vec![("WINEPREFIX".to_string(), "/p/pfx".to_string())]);

        // a Steam prefix: Proton's own script, with what Steam would set
        let proton = Runner { steam: steam.clone(), proton: Some("/s/steamapps/common/Proton 9.0".into()), wine: Some("/usr/bin/wine".into()), ..base.clone() };
        let run = command(exe, &args, &proton).unwrap();
        assert_eq!(run.program, PathBuf::from("/s/steamapps/common/Proton 9.0/proton"));
        assert_eq!(run.args[..2], s(&["run", "/p/pfx/drive_c/XXMI/Resources/Bin/XXMI Launcher.exe"])[..]);
        assert!(run.env.contains(&("STEAM_COMPAT_DATA_PATH".to_string(), "/s/steamapps/compatdata/4162040".to_string())));
        assert!(run.env.contains(&("SteamAppId".to_string(), "4162040".to_string())));

        // umu-run when it's there
        let umu = Runner { umu: Some("/usr/bin/umu-run".into()), ..proton.clone() };
        let run = command(exe, &args, &umu).unwrap();
        assert_eq!(run.program, PathBuf::from("/usr/bin/umu-run"));
        assert!(run.env.contains(&("PROTONPATH".to_string(), "/s/steamapps/common/Proton 9.0".to_string())));

        // plain Wine in its prefix
        let wine = Runner { wine: Some("/usr/bin/wine".into()), ..base.clone() };
        let run = command(exe, &args, &wine).unwrap();
        assert_eq!((run.program, run.args.len()), (PathBuf::from("/usr/bin/wine"), 4));
        assert_eq!(run.env, vec![("WINEPREFIX".to_string(), "/p/pfx".to_string())]);
    }

    #[test]
    fn reads_steams_prefix_layout() {
        let roots = vec![PathBuf::from("/home/a/.local/share/Steam")];
        let got = steam_prefix(Path::new("/mnt/sd/SteamLibrary/steamapps/compatdata/4162040/pfx"), &roots).unwrap();
        assert_eq!(got, (roots[0].clone(), PathBuf::from("/mnt/sd/SteamLibrary/steamapps/compatdata/4162040"), "4162040".to_string()));
        assert!(steam_prefix(Path::new("/home/a/Games/zzz"), &roots).is_none());
        let info = "9.0-203\n/home/a/.local/share/Steam/steamapps/common/Proton 9.0 (Beta)/files/share/fonts/\n/home/a/.local/share/Steam/steamapps/common/Proton 9.0 (Beta)/files/lib/\n";
        assert_eq!(proton_from_info(info), Some(PathBuf::from("/home/a/.local/share/Steam/steamapps/common/Proton 9.0 (Beta)")));
        assert_eq!(proton_from_info("9.0\n"), None);
    }
}
