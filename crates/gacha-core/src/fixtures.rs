//! Fake installs for testing: an XXMI install per game with an empty Mods folder, and for every other mod manager
//! gachamod reads (docs/managers.md) a Mods folder plus that manager's own files the way it leaves them. Owner:
//! MODTOOLS area (docs/spec.md, "Moving from other managers"). The sandbox (sandbox.rs, `GACHAMOD_SANDBOX`) and the
//! Testing page build their libraries with it; migrate.rs tests import from it.
//!
//! Layout under `root` (the sandbox folder):
//! - `XXMI Launcher/` the XXMI root: `XXMI Launcher Config.json`, one importer folder per game (`GIMI/d3dx.ini`,
//!   `GIMI/Mods`).
//! - `Loaders/<game id>/` a community 3DMigoto loader for games outside XXMI (`d3dx.ini`, `Mods`).
//! - `Games/<launcher's folder>/<game folder>/` a fake game install: the exe (empty) and the child folder that proves it.
//! - `registry.json` (registry.rs) and files under `AppData/Roaming` and `ProgramData`: what the launcher each game came
//!   with (`via`) leaves for others to find it by.
//! - `AppData/Roaming`, `AppData/Local`, `Home` (with Desktop, Downloads, Documents): where managers keep their own
//!   files, standing in for %APPDATA%, %LOCALAPPDATA% and %USERPROFILE%.
//!
//! A manager's library is the same 24 mods every time (`catalog`): six characters, one mod of each on plus a few
//! more, most with a GameBanana link, half with a picture, a few adult, and two whose variants are folders of their
//! own (one on, one off). Each manager lays them out and records them its own way (fixtures/managers.rs), the ones for
//! `.pak` mods the first six (fixtures/paks.rs). Nothing here touches a real folder: every path is under `root`.

use crate::error::{Error, Result};
use crate::games::{self, GameDef};
use crate::registry::{self, Hive};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

mod managers;
mod paks;
#[cfg(test)]
pub(crate) use managers::rosedb;
#[cfg(test)]
pub(crate) use paks::{set, utoc};

/// A manager the fixtures can fake, and the games it serves.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FixtureManager {
    pub key: &'static str,
    pub name: &'static str,
    pub games: Vec<&'static str>,
}

/// What `build` made.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FixtureInfo {
    /// The importer's Mods folder. For a game with `.pak` mods the one it loads them from, not made yet.
    pub mods_dir: PathBuf,
    pub xxmi_root: PathBuf,
    /// The manager's own files (settings, databases, presets), outside the mod folders.
    pub manager_files: Vec<PathBuf>,
    /// Mod folders made (on and off, inside Mods and in the manager's own folder).
    pub mods: usize,
}

pub fn xxmi_root(root: &Path) -> PathBuf { root.join("XXMI Launcher") }
pub fn roaming(root: &Path) -> PathBuf { root.join("AppData").join("Roaming") }
pub fn local(root: &Path) -> PathBuf { root.join("AppData").join("Local") }
pub fn home(root: &Path) -> PathBuf { root.join("Home") }
pub fn program_data(root: &Path) -> PathBuf { root.join("ProgramData") }
/// A community loader's folder (d3dx.ini and Mods) for a game outside XXMI.
pub fn loader_dir(root: &Path, game: &str) -> PathBuf { root.join("Loaders").join(game) }

/// How the made-up PC got a game. Detection (games.rs) reads what each of these leaves behind.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Via {
    HoYoPlay, Kuro, Gryphline, Steam, Epic,
    /// A launcher for this game alone, which Windows lists among the installed apps.
    Own,
    /// None that gachamod knows: Windows only remembers that the game ran.
    Ran,
}

/// Each launcher has a game, so a sandbox with every game tries them all.
pub(crate) fn via(g: &GameDef) -> Via {
    match g.id {
        "gi" | "hsr" | "zzz" | "pp" => Via::HoYoPlay,
        "ww" => Via::Kuro,
        "ef" => Via::Gryphline,
        "sp" => Via::Own,
        "nte" => Via::Epic,
        _ if g.steam_app.is_some() => Via::Steam,
        _ => Via::Ran,
    }
}

/// The folder a launcher installs its games into.
fn games_of(root: &Path, g: &GameDef, via: Via) -> PathBuf {
    let games = root.join("Games");
    // detection reads the launchers on Windows only
    if !cfg!(windows) { return games; }
    match via {
        Via::HoYoPlay => games.join("HoYoPlay").join("games"),
        Via::Kuro => games.join("Wuthering Waves"),
        Via::Gryphline => games.join("GRYPHLINK").join("games"),
        Via::Steam => games.join("SteamLibrary").join("steamapps").join("common"),
        Via::Epic => games.join("Epic Games"),
        Via::Own if g.id == "sp" => games.join("SilverPalaceLauncherGlobal"),
        Via::Own | Via::Ran => games,
    }
}

fn dir_via(root: &Path, g: &GameDef, via: Via) -> PathBuf {
    // "Persona 5: The Phantom X"
    games_of(root, g, via).join(g.folder_names.first().copied().unwrap_or(g.name).replace(':', ""))
}

/// The fake game install folder.
pub fn game_dir(root: &Path, g: &GameDef) -> PathBuf { dir_via(root, g, via(g)) }

/// The Unreal project's folder in a game's.
fn project_dir(game_dir: &Path, g: &GameDef) -> PathBuf {
    g.folder_children.first().into_iter().flat_map(|c| c.split('\\')).fold(game_dir.to_path_buf(), |d, p| d.join(p))
}

/// The folder holding d3dx.ini and Mods for a game.
pub fn importer_dir(root: &Path, g: &GameDef) -> PathBuf {
    if g.xxmi { xxmi_root(root).join(g.importer) } else { loader_dir(root, g.id) }
}

/// Every manager the fixtures can build.
pub fn managers() -> Vec<FixtureManager> {
    managers::ALL.iter().map(|m| FixtureManager { key: m.key, name: m.name, games: m.games.to_vec() }).collect()
}

/// Build a fake install of `game` under `root`, with `manager`'s library in it (`None`: a fresh XXMI install with an
/// empty Mods folder). Building another game in the same root adds to the same XXMI install.
pub fn build(root: &Path, game: &str, manager: Option<&str>) -> Result<FixtureInfo> { build_listed(root, game, manager).map(|(i, _)| i) }

/// `build`, with the library as the manager holds it (what an import should bring in).
pub(crate) fn build_listed(root: &Path, game: &str, manager: Option<&str>) -> Result<(FixtureInfo, Vec<FakeMod>)> { build_from(root, game, manager, catalog(game)) }

/// `build_listed` with these mods.
pub(crate) fn build_from(root: &Path, game: &str, manager: Option<&str>, list: Vec<FakeMod>) -> Result<(FixtureInfo, Vec<FakeMod>)> {
    let g = games::def(game).ok_or_else(|| Error::Invalid(format!("Unknown game {game}")))?;
    let mut info = fresh(root, g)?;
    let Some(key) = manager else { return Ok((info, Vec::new())) };
    let m = managers::ALL.iter().find(|m| m.key == key).ok_or_else(|| Error::Invalid(format!("No fixture for {key}")))?;
    if !m.games.contains(&game) {
        return Err(Error::Invalid(format!("{} doesn't manage {}", m.name, g.short)));
    }
    let mut c = managers::Ctx { root: root.to_path_buf(), game: g, mods: info.mods_dir.clone(), importer: importer_dir(root, g), list, files: Vec::new(), made: 0 };
    (m.build)(&mut c)?;
    info.manager_files = c.files;
    info.mods = c.made;
    Ok((info, c.list))
}

// ── the library every manager gets ──

/// One mod of a fake library.
#[derive(Debug, Clone)]
pub struct FakeMod {
    pub character: &'static str,
    pub name: String,
    /// The GameBanana mod id, for the ones with a link.
    pub gb: Option<u64>,
    pub on: bool,
    pub picture: bool,
    pub author: &'static str,
    pub tag: &'static str,
    /// For adults, where the manager says so.
    pub adult: bool,
    /// The texture hash its ini overrides.
    pub hash: String,
    /// Its inis are in folders of their own (`VARIANTS`).
    pub variants: bool,
}

/// The folders of a mod with `variants`: the player had the first on and the second off.
pub const VARIANTS: [&str; 2] = ["Day", "DISABLED_Night"];

impl FakeMod {
    pub fn url(&self) -> Option<String> { self.gb.map(|id| format!("https://gamebanana.com/mods/{id}")) }
}

/// The characters a game's fake library uses (names from its roster).
pub fn characters(game: &str) -> &'static [&'static str] {
    match game {
        "gi" => &["Raiden Shogun", "Hu Tao", "Furina", "Nahida", "Kamisato Ayaka", "Yae Miko"],
        "hsr" => &["Kafka", "Firefly", "Acheron", "March 7th", "Silver Wolf", "Robin"],
        "zzz" => &["Ellen Joe", "Jane Doe", "Hoshimi Miyabi", "Nicole Demara", "Burnice White", "Zhu Yuan"],
        "ww" => &["Jinhsi", "Camellya", "Changli", "Shorekeeper", "Carlotta", "Rover Female"],
        "hi3" => &["Kiana Kaslana", "Raiden Mei", "Bronya Zaychik", "Elysia"],
        "ef" => &["Endministrator (F)", "Chen Qianyu", "Zhuang Fangyi", "Endministrator (M)"],
        "sp" => &["Munin", "Alf", "Cordelia", "Argos"],
        "nte" => &["Hathor", "Akane", "Edgar", "Blackbird"],
        _ => &["Hero", "Rival", "Mentor", "Friend"],
    }
}

const LOOKS: &[&str] = &["Maid", "Swimsuit", "Bunny", "Kimono", "Casual", "Winter Coat", "Office", "Idol", "Gothic", "Summer Dress", "Sailor", "Nurse", "Witch", "Racer", "Knight", "Hoodie"];
const AUTHORS: &[&str] = &["Sunfall", "Moonlit", "Kiwi", "Ren"];
const TAGS: &[&str] = &["Outfit", "Recolor", "Accessory"];

/// The 24 mods of a fake library: each character's first mod on, a few more on, most linked, half with a picture.
pub fn catalog(game: &str) -> Vec<FakeMod> {
    let chars = characters(game);
    (0..24usize).map(|i| FakeMod {
        character: chars[i % chars.len()],
        // past the 16th the look shifts by one, so no character gets the same look twice
        name: format!("{} {}", chars[i % chars.len()], LOOKS[(i + i / LOOKS.len()) % LOOKS.len()]),
        gb: (i % 4 != 3).then(|| 500_000 + i as u64 * 1031),
        on: i < chars.len() || i % 7 == 0,
        picture: i % 2 == 0,
        author: AUTHORS[i % AUTHORS.len()],
        tag: TAGS[i % TAGS.len()],
        adult: i % 4 == 2,
        hash: format!("{:08x}", 0x1a2b_0000u32 + i as u32),
        // both with a link and a picture, both adult: one on, and one off that JASM keeps options for
        variants: i == 2 || i == 6,
    }).collect()
}

/// A 1x1 PNG, for mod pictures.
pub const TINY_PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01,
    0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41,
    0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49,
    0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

/// A PC with nothing on it that gachamod knows: the empty profile folders and an empty registry.
pub(crate) fn empty(root: &Path) -> Result<()> {
    for d in [roaming(root), local(root), home(root).join("Desktop"), home(root).join("Downloads"), home(root).join("Documents")] {
        fs::create_dir_all(d)?;
    }
    if !registry::file(root).exists() { fs::write(registry::file(root), "{}")?; }
    Ok(())
}

/// The fake game folder, and what the launcher it came with leaves for others to find it by.
pub(crate) fn game(root: &Path, g: &GameDef, via: Via) -> Result<()> {
    empty(root)?;
    let gdir = dir_via(root, g, via);
    fs::create_dir_all(&gdir)?;
    let touch = |p: PathBuf| -> Result<()> {
        if let Some(d) = p.parent() { fs::create_dir_all(d)?; }
        if !p.exists() { fs::write(p, b"")?; }
        Ok(())
    };
    if let Some(exe) = g.exe_names.first() { touch(gdir.join(exe))?; }
    if g.paks() {
        let project = project_dir(&gdir, g);
        fs::create_dir_all(project.join("Content").join("Paks"))?;
        if let Some(exe) = g.process_names.first() { touch(project.join("Binaries").join("Win64").join(exe))?; }
    } else {
        for c in g.folder_children { fs::create_dir_all(gdir.join(c))?; }
    }
    let text = |p: &Path| p.to_string_lossy().into_owned();
    let json = |v: serde_json::Value| v.to_string();
    let put = |p: PathBuf, body: String| -> Result<()> { if let Some(d) = p.parent() { fs::create_dir_all(d)?; } Ok(fs::write(p, body)?) };
    match via {
        Via::HoYoPlay => {
            // one file for all its games, their JSON between other bytes
            let at = roaming(root).join("Cognosphere").join("HYP").join("1_0").join("data").join("gamedata.dat");
            let had = fs::read_to_string(&at).unwrap_or_default();
            put(at, format!("{had}\u{1}{}{}", g.id, json(serde_json::json!({ "gameBiz": g.id, "installPath": text(&gdir) }))))?;
        }
        Via::Kuro => put(roaming(root).join("KRLauncher").join("G153").join("C50004").join("kr_starter_game.json"), json(serde_json::json!({ "path": text(&gdir) })))?,
        Via::Gryphline => registry::make(root, Hive::User, r"Software\GRYPHLINK\Launcher\global", &[("install_path", &text(&root.join("Games").join("GRYPHLINK")))])?,
        Via::Steam => {
            let steam = root.join("Program Files (x86)").join("Steam");
            let library = root.join("Games").join("SteamLibrary");
            let quoted = |p: &Path| text(p).replace('\\', "\\\\");
            registry::make(root, Hive::User, r"Software\Valve\Steam", &[("SteamPath", &text(&steam).replace('\\', "/"))])?;
            put(steam.join("steamapps").join("libraryfolders.vdf"), format!("\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n", quoted(&steam), quoted(&library)))?;
            let (app, folder) = (g.steam_app.unwrap_or_default(), gdir.file_name().unwrap_or_default().to_string_lossy().into_owned());
            put(library.join("steamapps").join(format!("appmanifest_{app}.acf")), format!("\"AppState\"\n{{\n\t\"appid\"\t\t\"{app}\"\n\t\"installdir\"\t\t\"{folder}\"\n}}\n"))?;
        }
        Via::Epic => {
            put(program_data(root).join("Epic").join("EpicGamesLauncher").join("Data").join("Manifests").join(format!("{}.item", g.id)),
                json(serde_json::json!({ "AppName": format!("made-up-{}", g.id), "DisplayName": g.name, "InstallLocation": text(&gdir) })))?;
            let exe = root.join("Program Files (x86)").join("Epic Games").join("Launcher").join("Portal").join("Binaries").join("Win64").join("EpicGamesLauncher.exe");
            registry::make(root, Hive::Classes, r"com.epicgames.launcher\shell\open\command", &[("", &format!("\"{}\" %1", text(&exe)))])?;
            touch(exe)?;
            // what tells its copies from the others
            let library = if g.id == "nte" { Some(gdir.join("NTEGlobal")) } else if g.paks() { Some(project_dir(&gdir, g).join("Binaries").join("Win64")) } else { None };
            if let Some(d) = library { touch(d.join("EOSSDK-Win64-Shipping.dll"))?; }
        }
        Via::Own => {
            let at = if g.id == "sp" { games_of(root, g, via) } else { gdir.clone() };
            let exe = at.join(if g.id == "sp" { "Launcher.exe" } else { g.exe_names.first().copied().unwrap_or_default() });
            registry::make(root, Hive::Machine, &format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{}", if g.id == "sp" { "SilverPalaceLauncherGlobal" } else { "NTEGlobalLauncher" }),
                &[("DisplayName", g.name), ("DisplayIcon", &format!("{},0", text(&exe))), ("InstallLocation", &text(&at))])?;
            touch(exe)?;
        }
        Via::Ran => registry::make(root, Hive::User, games::RAN, &[(&format!("{}.FriendlyAppName", text(&gdir.join(g.exe_names.first().copied().unwrap_or_default()))), g.name)])?,
    }
    Ok(())
}

/// The fake game with its launcher, and the XXMI install (or community loader) for it.
fn fresh(root: &Path, g: &GameDef) -> Result<FixtureInfo> {
    game(root, g, via(g))?;
    let gdir = game_dir(root, g);
    if g.paks() {
        let project = project_dir(&gdir, g);
        let mods = if g.id == "sp" { crate::paks::target(&project) } else { project.join("Content").join("Paks").join(crate::paks::TILDE_MODS) };
        return Ok(FixtureInfo { mods_dir: mods, xxmi_root: xxmi_root(root), manager_files: Vec::new(), mods: 0 });
    }
    let imp = importer_dir(root, g);
    let mods = imp.join("Mods");
    fs::create_dir_all(&mods)?;
    let d3dx = imp.join("d3dx.ini");
    if !d3dx.exists() { fs::write(&d3dx, "[Loader]\ntarget = ".to_string() + g.exe_names.first().copied().unwrap_or("") + "\n")?; }
    let xr = xxmi_root(root);
    if g.xxmi { write_xxmi_config(&xr, g, &gdir)?; }
    Ok(FixtureInfo { mods_dir: mods, xxmi_root: xr, manager_files: Vec::new(), mods: 0 })
}

/// Adds `g`'s importer to XXMI Launcher's config, keeping the importers already there.
fn write_xxmi_config(xr: &Path, g: &GameDef, gdir: &Path) -> Result<()> {
    fs::create_dir_all(xr)?;
    let path = xr.join(crate::xxmi::CONFIG_FILE);
    let mut cfg: serde_json::Value = fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_else(|| serde_json::json!({
            "Launcher": { "enabled_importers": [], "active_importer": g.importer },
            "Packages": { "packages": { "Launcher": { "deployed_version": "1.9.2", "latest_version": "1.9.2" } } },
            "Importers": {}
        }));
    let code = g.importer;
    if let Some(list) = cfg["Launcher"]["enabled_importers"].as_array_mut() {
        if !list.iter().any(|x| x.as_str() == Some(code)) { list.push(code.into()); }
    }
    cfg["Packages"]["packages"][code] = serde_json::json!({ "deployed_version": "0.9.0", "latest_version": "0.9.0" });
    cfg["Importers"][code] = serde_json::json!({
        "Importer": { "game_folder": gdir.to_string_lossy(), "importer_folder": format!("{code}/") },
        "Migoto": { "enable_hunting": false, "dump_shaders": false, "mute_warnings": true }
    });
    fs::write(&path, serde_json::to_string_pretty(&cfg).map_err(|e| Error::Invalid(e.to_string()))?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gachamod-fixtures-{tag}-{}", crate::library::new_id()));
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn fresh_xxmi_install_has_an_empty_mods_folder() {
        let root = temp("fresh");
        let a = build(&root, "gi", None).unwrap();
        let b = build(&root, "zzz", None).unwrap();
        assert!(a.mods_dir.is_dir() && b.mods_dir.is_dir());
        assert_eq!(fs::read_dir(&a.mods_dir).unwrap().count(), 0);
        let st = crate::xxmi::status_from(&a.xxmi_root, &serde_json::from_str(&fs::read_to_string(a.xxmi_root.join(crate::xxmi::CONFIG_FILE)).unwrap()).unwrap());
        let codes: Vec<_> = st.importers.iter().map(|i| i.code.as_str()).collect();
        assert!(codes.contains(&"GIMI") && codes.contains(&"ZZMI"), "{codes:?}");
        assert_eq!(st.importers.iter().find(|i| i.code == "GIMI").unwrap().importer_dir.as_deref().map(PathBuf::from), Some(a.mods_dir.parent().unwrap().to_path_buf()));
        fs::remove_dir_all(&root).unwrap();
    }

    /// Every game is found by what its launcher leaves, and nothing else: the search of a sandbox's `Games` is off then.
    #[cfg(windows)]
    #[test]
    fn games_are_found_through_their_launchers() {
        use Via::*;
        let mut ways: Vec<(&str, Via)> = games::GAMES.iter().map(|g| (g.id, via(g))).collect();
        for (id, w) in [("zzz", Steam), ("zzz", Epic), ("gi", Epic), ("sp", Epic), ("nte", Own), ("nte", Steam), ("ef", Steam), ("ww", Ran)] { ways.push((id, w)); }
        for w in [HoYoPlay, Kuro, Gryphline, Steam, Epic, Own, Ran] { assert!(ways.iter().any(|(_, x)| *x == w), "{w:?} is tried"); }
        for (id, w) in ways {
            let (root, g) = (temp("via"), games::def(id).unwrap());
            game(&root, g, w).unwrap();
            crate::sandbox::with_root(&root, || {
                let found = games::discover(None);
                assert_eq!(found.iter().map(|f| (f.game, f.game_dir.clone())).collect::<Vec<_>>(), [(id, Some(dir_via(&root, g, w)))], "{id} through {w:?}");
                let ways = {
                    fs::create_dir_all(root.join("data")).unwrap();
                    let db = crate::db::Db::open(&root.join("data").join("gachamod.sqlite")).unwrap();
                    games::apply(&db, &found).unwrap();
                    crate::launch::config(&db, id).unwrap().epic_ways
                };
                assert_eq!(ways, if w == Epic && g.paks() { vec!["epic"] } else { vec![] }, "{id} through {w:?}");
                // without the launcher's own files nothing knows where it is
                fs::remove_dir_all(roaming(&root)).unwrap();
                let _ = fs::remove_dir_all(program_data(&root));
                fs::write(registry::file(&root), "{}").unwrap();
                assert!(games::discover(None).is_empty(), "{id} through {w:?}");
            });
            fs::remove_dir_all(&root).unwrap();
        }
    }


    #[test]
    fn every_manager_builds_for_every_game_it_serves() {
        let ms = managers();
        assert!(ms.len() >= 25, "{}", ms.len());
        for m in &ms {
            for g in &m.games {
                let root = temp(m.key);
                let info = build(&root, g, Some(m.key)).unwrap_or_else(|e| panic!("{} {g}: {e}", m.key));
                let mods = if games::def(g).unwrap().paks() { 6..=12 } else { 20..=60 };
                assert!(mods.contains(&info.mods), "{} {g}: {} mods", m.key, info.mods);
                assert!(info.manager_files.iter().all(|f| f.exists()), "{} {g}: {:?}", m.key, info.manager_files);
                let _ = fs::remove_dir_all(&root);
            }
        }
    }
}
