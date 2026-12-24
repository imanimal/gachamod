//! Fake installs for testing: an XXMI install per game with an empty Mods folder, and for every other mod manager
//! gachamod reads (docs/managers.md) a Mods folder plus that manager's own files the way it leaves them. Owner:
//! MODTOOLS area (docs/spec.md, "Moving from other managers"). The sandbox (sandbox.rs, `GACHAMOD_SANDBOX`) and the
//! Testing page build their libraries with it; migrate.rs tests import from it.
//!
//! Layout under `root` (the sandbox folder):
//! - `XXMI Launcher/` the XXMI root: `XXMI Launcher Config.json`, one importer folder per game (`GIMI/d3dx.ini`,
//!   `GIMI/Mods`).
//! - `Loaders/<game id>/` a community 3DMigoto loader for games outside XXMI (`d3dx.ini`, `Mods`).
//! - `Games/<game folder>/` a fake game install: the exe (empty) and the child folder that proves it.
//! - `AppData/Roaming`, `AppData/Local`, `Home` (with Desktop, Downloads, Documents): where managers keep their own
//!   files, standing in for %APPDATA%, %LOCALAPPDATA% and %USERPROFILE%.
//!
//! A manager's library is the same 24 mods every time (`catalog`): six characters, one mod of each on plus a few
//! more, most with a GameBanana link, half with a picture, a few adult, and two whose variants are folders of their
//! own (one on, one off). Each manager lays them out and records them its own way (fixtures/managers.rs). Nothing here
//! touches a real folder: every path is under `root`.

use crate::error::{Error, Result};
use crate::games::{self, GameDef};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

mod managers;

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
/// A community loader's folder (d3dx.ini and Mods) for a game outside XXMI.
pub fn loader_dir(root: &Path, game: &str) -> PathBuf { root.join("Loaders").join(game) }

/// The fake game install folder.
pub fn game_dir(root: &Path, g: &GameDef) -> PathBuf {
    root.join("Games").join(g.folder_names.first().copied().unwrap_or(g.name))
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

/// The XXMI install (or community loader), the fake game folder and the empty profile folders.
fn fresh(root: &Path, g: &GameDef) -> Result<FixtureInfo> {
    for d in [roaming(root), local(root), home(root).join("Desktop"), home(root).join("Downloads"), home(root).join("Documents")] {
        fs::create_dir_all(d)?;
    }
    let gdir = game_dir(root, g);
    for c in g.folder_children { fs::create_dir_all(gdir.join(c))?; }
    fs::create_dir_all(&gdir)?;
    if let Some(exe) = g.exe_names.first() {
        let p = gdir.join(exe);
        if !p.exists() { fs::write(p, b"")?; }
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

    #[test]
    fn every_manager_builds_for_every_game_it_serves() {
        let ms = managers();
        assert!(ms.len() >= 25, "{}", ms.len());
        for m in &ms {
            for g in &m.games {
                let root = temp(m.key);
                let info = build(&root, g, Some(m.key)).unwrap_or_else(|e| panic!("{} {g}: {e}", m.key));
                assert!((20..=60).contains(&info.mods), "{} {g}: {} mods", m.key, info.mods);
                assert!(info.manager_files.iter().all(|f| f.exists()), "{} {g}: {:?}", m.key, info.manager_files);
                let _ = fs::remove_dir_all(&root);
            }
        }
    }
}
