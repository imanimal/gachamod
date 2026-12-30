//! The game registry and where each game lives on this PC. Owner: SYSTEM area (docs/spec.md).
//!
//! `GAMES` is the list of supported games: the built-in table with the remote game data applied (remote_games.rs),
//! which can also add a game from `WAITING` (one with no modding scene yet, like Petit Planet).
//! Detection (`detect`) fills the `game_paths` table from XXMI
//! Launcher's config first, then known launcher folders and registry keys. Every other area asks this module for a
//! game's folders through `mods_dir` / `importer_dir` / `game_dir`, never by reading settings itself.

use crate::db::Db;
use crate::error::{Error, Result};
use crate::model::GameState;
use crate::registry::{self, Hive};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS game_paths (
    game TEXT PRIMARY KEY,
    game_dir TEXT,
    importer_dir TEXT,
    mods_dir TEXT,
    via_xxmi INTEGER NOT NULL DEFAULT 0,
    shown INTEGER,
    detected_at INTEGER
);
";

/// `user_set`: the folders were picked by hand, so detection leaves them alone while they exist.
pub fn migrate(db: &Db) -> Result<()> {
    if !db.has_column("game_paths", "user_set")? {
        db.conn.execute_batch("ALTER TABLE game_paths ADD COLUMN user_set INTEGER NOT NULL DEFAULT 0;")?;
    }
    Ok(())
}

/// One supported game. Data from docs/research.md (XXMI's importer packages and the live GameBanana API).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameDef {
    pub id: &'static str,
    pub name: &'static str,
    pub short: &'static str,
    /// XXMI importer code ("GIMI"), "3DMigoto" for community loaders outside XXMI, or "Unreal" for a game that loads
    /// .pak mods by itself (paks.rs).
    pub importer: &'static str,
    /// XXMI Launcher manages this importer.
    pub xxmi: bool,
    pub gamebanana_id: u32,
    /// GameBanana category whose children are one category per character (icons are portraits).
    pub gb_character_category: Option<u64>,
    pub accent: &'static str,
    pub theme: &'static str,
    /// The game's executable names (the first is the one to start).
    pub exe_names: &'static [&'static str],
    /// Process names that mean the game is running.
    pub process_names: &'static [&'static str],
    /// Folder names the game's install folder usually has.
    pub folder_names: &'static [&'static str],
    /// A child folder or file that proves a folder is the game's install folder.
    pub folder_children: &'static [&'static str],
    pub steam_app: Option<u32>,
}

impl GameDef {
    /// The game reads its mods when it starts, as `.pak` sets in its own folder (paks.rs): no 3DMigoto, no reload, and
    /// nothing changes while it runs.
    pub fn paks(&self) -> bool { self.importer == "Unreal" }

    /// The Unreal project's folder in the game's, the one with `Content` and `Binaries`. A game can keep one for each
    /// picture quality: the one whose exe was updated last is the one it plays.
    pub fn project_in(&self, game_dir: &Path) -> Option<PathBuf> {
        let exe = |d: &Path| self.process_names.iter().find_map(|e| d.join("Binaries").join("Win64").join(e).metadata().ok()?.modified().ok());
        self.folder_children.iter().map(|c| c.split('\\').fold(game_dir.to_path_buf(), |d, p| d.join(p))).filter(|d| d.is_dir())
            // the first of equals: max_by_key takes the last
            .rev().max_by_key(|d| exe(d))
    }
}

/// Every supported game. Reads like a slice (`GAMES.iter()`, `for g in GAMES`, `GAMES[0]`); what it holds can change
/// when the remote game data fills in a game's GameBanana page or mod loader (remote_games.rs).
#[derive(Clone, Copy)]
pub struct Games;
pub static GAMES: Games = Games;

static LIVE: std::sync::RwLock<Option<&'static [GameDef]>> = std::sync::RwLock::new(None);

/// The games as they are now: the built-in table, or the one with remote data applied.
pub fn all() -> &'static [GameDef] { LIVE.read().ok().and_then(|g| *g).unwrap_or(BUILT_IN) }

/// The built-in table, before any remote data.
pub fn built_in() -> &'static [GameDef] { BUILT_IN }

/// Games left out of the list until the remote data lists them.
pub fn waiting() -> &'static [GameDef] { WAITING }

/// Replace the games with a table that has remote data applied. Only remote_games.rs calls this.
pub(crate) fn set_live(list: &'static [GameDef]) {
    if let Ok(mut g) = LIVE.write() { *g = Some(list); }
}

impl std::ops::Deref for Games {
    type Target = [GameDef];
    fn deref(&self) -> &[GameDef] { all() }
}

impl IntoIterator for Games {
    type Item = &'static GameDef;
    type IntoIter = std::slice::Iter<'static, GameDef>;
    fn into_iter(self) -> Self::IntoIter { all().iter() }
}

/// Games that show in the game rail as soon as their game folder is found, before they have a mod loader.
const SHOW_INSTALLED: &[&str] = &["pp"];

static BUILT_IN: &[GameDef] = &[
    GameDef { id: "gi", name: "Genshin Impact", short: "Genshin", importer: "GIMI", xxmi: true, gamebanana_id: 8552, gb_character_category: Some(18140),
        accent: "#d3bc8e", theme: "gi", exe_names: &["GenshinImpact.exe", "YuanShen.exe"], process_names: &["GenshinImpact.exe", "YuanShen.exe"],
        folder_names: &["Genshin Impact Game"], folder_children: &["GenshinImpact_Data", "YuanShen_Data"], steam_app: None },
    GameDef { id: "hsr", name: "Honkai: Star Rail", short: "Star Rail", importer: "SRMI", xxmi: true, gamebanana_id: 18366, gb_character_category: Some(22832),
        accent: "#a596f5", theme: "hsr", exe_names: &["StarRail.exe"], process_names: &["StarRail.exe"],
        folder_names: &["Star Rail Games"], folder_children: &["StarRail_Data"], steam_app: None },
    GameDef { id: "zzz", name: "Zenless Zone Zero", short: "ZZZ", importer: "ZZMI", xxmi: true, gamebanana_id: 19567, gb_character_category: Some(30305),
        accent: "#ff7a1c", theme: "zzz", exe_names: &["ZenlessZoneZero.exe", "ZenlessZoneZeroBeta.exe"], process_names: &["ZenlessZoneZero.exe", "ZenlessZoneZeroBeta.exe"],
        folder_names: &["ZenlessZoneZero Game"], folder_children: &["ZenlessZoneZero_Data"], steam_app: Some(4162040) },
    GameDef { id: "ww", name: "Wuthering Waves", short: "WuWa", importer: "WWMI", xxmi: true, gamebanana_id: 20357, gb_character_category: Some(29524),
        accent: "#e9d58a", theme: "ww", exe_names: &["Wuthering Waves.exe"], process_names: &["Client-Win64-Shipping.exe"],
        folder_names: &["Wuthering Waves Game"], folder_children: &["Client", "Engine"], steam_app: Some(3513350) },
    GameDef { id: "hi3", name: "Honkai Impact 3rd", short: "HI3", importer: "HIMI", xxmi: true, gamebanana_id: 10349, gb_character_category: Some(23620),
        accent: "#59c3f5", theme: "hi3", exe_names: &["BH3.exe"], process_names: &["BH3.exe"],
        folder_names: &["Honkai Impact 3rd game"], folder_children: &["BH3_Data"], steam_app: Some(1671200) },
    GameDef { id: "ef", name: "Arknights: Endfield", short: "Endfield", importer: "EFMI", xxmi: true, gamebanana_id: 21842, gb_character_category: Some(42770),
        accent: "#f2e33a", theme: "ef", exe_names: &["Endfield.exe"], process_names: &["Endfield.exe"],
        folder_names: &["EndField Game"], folder_children: &["Endfield_Data"], steam_app: Some(4732690) },
    // community 3DMigoto loaders, not in XXMI: the user points at the loader's folder (it holds d3dx.ini and Mods).
    // Exe names marked TODO in docs/spec.md are best guesses; SYSTEM confirms or leaves them for the user to set.
    GameDef { id: "pgr", name: "Punishing: Gray Raven", short: "PGR", importer: "3DMigoto", xxmi: false, gamebanana_id: 19942, gb_character_category: Some(35542),
        accent: "#e8433d", theme: "default", exe_names: &["PGR.exe"], process_names: &["PGR.exe"], folder_names: &["Punishing Gray Raven"], folder_children: &[], steam_app: Some(4125930) },
    GameDef { id: "p5x", name: "Persona 5: The Phantom X", short: "P5X", importer: "3DMigoto", xxmi: false, gamebanana_id: 20149, gb_character_category: None,
        accent: "#e6001a", theme: "default", exe_names: &["P5X.exe"], process_names: &["P5X.exe"], folder_names: &[], folder_children: &[], steam_app: Some(3061570) },
    GameDef { id: "gf2", name: "Girls' Frontline 2: Exilium", short: "GF2", importer: "3DMigoto", xxmi: false, gamebanana_id: 19494, gb_character_category: None,
        accent: "#f0a33a", theme: "default", exe_names: &["GF2_Exilium.exe"], process_names: &["GF2_Exilium.exe"], folder_names: &["GF2Exilium"], folder_children: &[], steam_app: Some(3347400) },
    GameDef { id: "idv", name: "Identity V", short: "IDV", importer: "3DMigoto", xxmi: false, gamebanana_id: 19670, gb_character_category: None,
        accent: "#b9a77a", theme: "default", exe_names: &["dwrg.exe"], process_names: &["dwrg.exe"], folder_names: &[], folder_children: &[], steam_app: None },
    GameDef { id: "ss", name: "Stella Sora", short: "Stella", importer: "3DMigoto", xxmi: false, gamebanana_id: 23629, gb_character_category: None,
        accent: "#7fb7ff", theme: "default", exe_names: &["StellaSora.exe"], process_names: &["StellaSora.exe"], folder_names: &[], folder_children: &[], steam_app: Some(4813850) },
    GameDef { id: "at", name: "Action Taimanin", short: "Taimanin", importer: "3DMigoto", xxmi: false, gamebanana_id: 26307, gb_character_category: Some(51169),
        accent: "#c05cff", theme: "default", exe_names: &["ActionTaimanin.exe"], process_names: &["ActionTaimanin.exe"], folder_names: &[], folder_children: &[], steam_app: Some(1335200) },
    // the launcher installs into "SilverPalaceLauncherGlobal\Silver Palace" (also ...CN and ...Bilibili), Epic into
    // "SilverPalaceLauncherEpic\epic\Game\Silver Palace Epic"; the project folder "SilverPalace" is in it. Epic's copy may
    // come without the starter exe
    GameDef { id: "sp", name: "Silver Palace", short: "Silver Palace", importer: "Unreal", xxmi: false, gamebanana_id: 24145, gb_character_category: Some(52707),
        accent: "#d9b765", theme: "sp", exe_names: &["SilverPalaceClient.exe", "SilverPalace\\Binaries\\Win64\\SilverPalaceClient-Win64-Shipping.exe"],
        process_names: &["SilverPalaceClient-Win64-Shipping.exe"], folder_names: &["Silver Palace", "Silver Palace Epic", "Silver Palace BiliBili", r"epic\Game\Silver Palace Epic"], folder_children: &["SilverPalace"], steam_app: None },
    // the launcher, by region (worldwide, mainland China, Taiwan), and the project's folder "HT", which a higher picture
    // quality puts one folder further in. Mods load only with a mod loader the player installs (paks.rs)
    GameDef { id: "nte", name: "Neverness to Everness", short: "NTE", importer: "Unreal", xxmi: false, gamebanana_id: 23012, gb_character_category: Some(37906),
        accent: "#fe478f", theme: "nte", exe_names: &["NTEGlobalLauncher.exe", "NTELauncher.exe", "NTETWLauncher.exe"], process_names: &["HTGame.exe"],
        folder_names: &["Neverness To Everness", "NTE", "異環"], folder_children: &[r"Client\WindowsNoEditor\HT", r"fhd\Client\WindowsNoEditor\HT", r"hd\Client\WindowsNoEditor\HT"], steam_app: Some(4508340) },
];

/// Games with no modding scene yet. They stay out of the list until the remote game data sets `listed` for them
/// (curated/games.json, remote_games.rs), so they can come back without a release.
static WAITING: &[GameDef] = &[
    // No mod loader or GameBanana page yet (docs/petit-planet.md).
    // "Petit Planet Game" is HoYoPlay's folder, "PetitPlanet Game" the CN launcher's.
    GameDef { id: "pp", name: "Petit Planet", short: "Petit Planet", importer: "3DMigoto", xxmi: false, gamebanana_id: 0, gb_character_category: None,
        accent: "#7eba72", theme: "pp", exe_names: &["PetitPlanet.exe"], process_names: &["PetitPlanet.exe"],
        folder_names: &["Petit Planet Game", "PetitPlanet Game"], folder_children: &["PetitPlanet_Data"], steam_app: None },
];

pub fn def(id: &str) -> Option<&'static GameDef> { GAMES.iter().find(|g| g.id == id) }

/// The game's own icon as a PNG at `<data>/icons/<game>.png`, taken from its exe at 256 px and taken again when the
/// exe changes (an update). None when the game folder or exe isn't known, or off Windows.
pub fn icon(db: &Db, data_dir: &Path, id: &str) -> Result<Option<PathBuf>> {
    let g = require_def(id)?;
    let Some(dir) = paths(db, id)?.game_dir.map(PathBuf::from) else { return Ok(None) };
    let Some(exe) = crate::launch::game_exe(g, &dir) else { return Ok(None) };
    let modified = std::fs::metadata(&exe).and_then(|m| m.modified()).ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    let stamp = format!("{}|{modified}", exe.display());
    let key = format!("{id}.iconStamp");
    let out = data_dir.join("icons").join(format!("{id}.png"));
    if out.is_file() && db.setting(&key)?.as_deref() == Some(stamp.as_str()) { return Ok(Some(out)); }
    let Some(png) = crate::platform::exe_icon_png(&exe, 256) else { return Ok(None) };
    std::fs::create_dir_all(out.parent().unwrap_or(data_dir))?;
    // whole or not at all: a half-written icon would stay, since the stamp says it is current
    crate::xxmi::write_atomic(&out, &png)?;
    db.set_setting(&key, &stamp)?;
    Ok(Some(out))
}

/// When a game's own files last changed, as text to compare: its exe and the `config.ini` HoYoPlay keeps the version in. An update of the
/// game writes at least one of them. None: the game isn't on this PC.
pub(crate) fn stamp(db: &Db, g: &GameDef) -> Option<String> {
    let dir = PathBuf::from(paths(db, g.id).ok()?.game_dir?);
    // an Unreal game's launcher sits at the top, and the update changes the game's own exe further in
    let win = g.project_in(&dir).filter(|_| g.paks()).map(|p| p.join("Binaries").join("Win64"));
    let exe = win.and_then(|w| g.process_names.iter().map(|e| w.join(e)).find(|p| p.is_file())).or_else(|| crate::launch::game_exe(g, &dir));
    let time = |p: &Path| p.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs());
    let (exe, config) = (exe.and_then(|e| time(&e)), time(&dir.join("config.ini")));
    (exe.is_some() || config.is_some()).then(|| format!("{}/{}", exe.unwrap_or(0), config.unwrap_or(0)))
}

pub fn require_def(id: &str) -> Result<&'static GameDef> {
    def(id).ok_or_else(|| Error::Invalid(format!("Unknown game \"{id}\"")))
}

/// Folders the user set or detection found. `None` fields are unknown.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GamePaths {
    pub game_dir: Option<String>,
    pub importer_dir: Option<String>,
    pub mods_dir: Option<String>,
    pub via_xxmi: bool,
}

/// The saved folders for a game.
pub fn paths(db: &Db, id: &str) -> Result<GamePaths> {
    Ok(db.conn.query_row("SELECT game_dir, importer_dir, mods_dir, via_xxmi FROM game_paths WHERE game = ?1", [id], |r| {
        Ok(GamePaths { game_dir: r.get(0)?, importer_dir: r.get(1)?, mods_dir: r.get(2)?, via_xxmi: r.get::<_, i64>(3)? != 0 })
    }).optional()?.unwrap_or_default())
}

fn user_set(db: &Db, id: &str) -> Result<bool> {
    Ok(db.conn.query_row("SELECT user_set FROM game_paths WHERE game = ?1", [id], |r| r.get::<_, i64>(0)).optional()?.unwrap_or(0) != 0)
}

/// Save folders the user picked. Empty strings clear a folder. A missing mods_dir falls back to `<importer_dir>\Mods`.
/// Detection never overwrites these while they exist. A new game folder without the game in it is refused. `game_dir`
/// can be the game's exe instead of the folder: a copy whose exe has another name is picked that way, and the exe
/// becomes the launch options' "Different exe".
/// Picking XXMI's own loader folder for a game keeps launching it through XXMI.
pub fn save_paths(db: &Db, id: &str, p: &GamePaths) -> Result<()> {
    let mut p = p.clone();
    let picked = p.game_dir.as_deref().map(str::trim).filter(|d| !d.is_empty()).map(PathBuf::from);
    // the exe picked, when Play starts this game's exe itself: None in it is the one gachamod knows
    let mut picked_exe: Option<Option<String>> = None;
    if let (Some(mut dir), Some(g)) = (picked, def(id)) {
        // with XXMI Launcher starting the game, "Different exe" does nothing (launch.rs merge_config)
        let launch = crate::launch::config(db, id).ok().filter(|c| !c.xxmi_available);
        if dir.is_file() {
            let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            // an Unreal game's own exe, deep in its folder, isn't what starts it
            let known = g.exe_names.iter().any(|e| e.eq_ignore_ascii_case(&name)) || (g.paks() && g.process_names.iter().any(|e| e.eq_ignore_ascii_case(&name)));
            if launch.is_some() { picked_exe = Some((!known).then_some(name)); }
            dir.pop();
            p.game_dir = Some(dir.to_string_lossy().into_owned());
        }
        match find_game_dir_deep(g, &dir) {
            _ if matches!(picked_exe, Some(Some(_))) => {}
            // a folder around the game's own (the launcher's, the drive's Games folder) works too: the one with the exe
            // is saved
            Some(found) => p.game_dir = Some(found.to_string_lossy().into_owned()),
            // the one saved before comes along with every other folder edit, also while its drive isn't plugged in
            None if paths(db, id)?.game_dir.is_some_and(|was| Path::new(&was) == dir) => {}
            // another client of the game with its own exe name, which the player set
            None if launch.as_ref().is_some_and(|c| c.custom_exe.as_ref().is_some_and(|e| !e.trim().is_empty() && dir.join(e.trim()).is_file())) => {}
            None => {
                let exe = g.exe_names.join(" / ");
                // the window offers to pick the exe with the second one (lib/setup.ts pickGameFolder)
                return Err(Error::Invalid(if launch.is_none() { format!("There's no {exe} in that folder. Pick the folder {} is installed in", g.name) }
                    else { format!("There's no {exe} in that folder. Pick the folder {} is installed in, or the game's exe if it has another name", g.name) }));
            }
        }
    }
    if let (Some(dir), Some(g)) = (p.importer_dir.clone(), def(id).filter(|g| g.xxmi)) {
        if let Some((root, loader)) = in_xxmi(g, Path::new(dir.trim())) {
            // the XXMI known so far has no program to start: the one picked is the player's
            let known = db.setting("xxmi.root")?.filter(|s| !s.is_empty());
            if !crate::xxmi::find_root(known.as_deref()).is_some_and(|r| crate::xxmi::has_exe(&r)) { db.set_setting("xxmi.root", &root.to_string_lossy())?; }
            if !same_folder(&dir, &loader.to_string_lossy()) {
                if p.mods_dir.as_deref().is_some_and(|m| Path::new(m).starts_with(dir.trim())) { p.mods_dir = None; }
                p.importer_dir = Some(loader.to_string_lossy().into_owned());
                p.via_xxmi = false;
            }
        }
    }
    if let (false, Some(dir), true) = (p.via_xxmi, p.importer_dir.clone(), def(id).is_some_and(|g| g.xxmi)) {
        let root = db.setting("xxmi.root")?.filter(|s| !s.is_empty());
        p.via_xxmi = crate::xxmi::status_cached(root.as_deref()).is_some_and(|x| x.importers.iter().any(|i| {
            i.game.as_deref() == Some(id) && i.importer_dir.as_deref().is_some_and(|d| same_folder(d, &dir))
        }));
    }
    write_paths(db, id, &p, true)?;
    if p.game_dir.is_some() { db.clear_setting(&let_go(id))?; }
    if let Some(exe) = picked_exe { crate::launch::set_custom_exe(db, id, exe)?; }
    Ok(())
}

fn same_folder(a: &str, b: &str) -> bool {
    let norm = |s: &str| s.trim().trim_end_matches(['/', '\\']).replace('/', "\\").to_lowercase();
    norm(a) == norm(b)
}

/// A mod loader folder picked in XXMI Launcher's own folder (the folder itself, Resources or Resources\Bin, where its
/// exe is) stands for this game's loader there. (XXMI's folder, the loader folder); None for any other folder.
fn in_xxmi(g: &GameDef, picked: &Path) -> Option<(PathBuf, PathBuf)> {
    let root = picked.ancestors().take(3).find(|d| crate::xxmi::has_exe(d))?;
    let loader = crate::xxmi::status_cached(Some(&root.to_string_lossy()))
        .and_then(|x| x.importers.into_iter().find(|i| i.game.as_deref() == Some(g.id)).and_then(|i| i.importer_dir))
        .map_or_else(|| root.join(g.importer), PathBuf::from);
    let text = picked.to_string_lossy();
    [root.to_path_buf(), root.join("Resources"), root.join("Resources").join("Bin"), loader.clone()].iter()
        .any(|d| same_folder(&text, &d.to_string_lossy())).then(|| (root.to_path_buf(), loader))
}

/// Forget a game's mod loader after it was uninstalled (its game folder stays), so detection can find a new one.
pub fn forget_loader(db: &Db, id: &str) -> Result<()> {
    let p = paths(db, id)?;
    write_paths(db, id, &GamePaths { game_dir: p.game_dir, importer_dir: None, mods_dir: None, via_xxmi: false }, false)
}

/// Let go of a game that loads its mods by itself (reset.rs `disconnect`): where it is, and what was answered about it. Its mods stay in the
/// library. A search doesn't bring it back by itself, only the player does ("Find it", or picking its folder).
pub(crate) fn forget_game(db: &Db, id: &str) -> Result<()> {
    write_paths(db, id, &GamePaths { game_dir: None, ..paths(db, id)? }, false)?;
    for k in ["launch", "silverium", "anomaly", "anomalyUnfit", "skinKeyAsked", "loader", "programs", "programsFirst", "reshade", "optiscaler", "graphics", "epicVia", "closeOnLaunch", "liveMenu", "liveMenuKey", "liveMenuPad", "liveMenuBinds"] {
        db.clear_setting(&format!("{id}.{k}"))?;
    }
    db.set_setting(&let_go(id), "1")
}
fn let_go(id: &str) -> String { format!("{id}.disconnected") }

fn write_paths(db: &Db, id: &str, p: &GamePaths, by_user: bool) -> Result<()> {
    require_def(id)?;
    let clean = |s: &Option<String>| s.as_ref().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    if [&p.game_dir, &p.importer_dir, &p.mods_dir].into_iter().filter_map(clean).any(|d| !crate::sandbox::allows(Path::new(&d))) { crate::sandbox::refuse(crate::sandbox::NO_OUTSIDE)?; }
    let mods = clean(&p.mods_dir).or_else(|| clean(&p.importer_dir).map(|i| PathBuf::from(i).join("Mods").to_string_lossy().into_owned()))
        // nothing to install for a game that loads its mods by itself: they get a folder of gachamod's own
        .or_else(|| def(id).filter(|g| g.paks() && clean(&p.game_dir).is_some()).and_then(|g| crate::paks::make_home(db, g)).map(|m| m.to_string_lossy().into_owned()));
    db.conn.execute(
        "INSERT INTO game_paths (game, game_dir, importer_dir, mods_dir, via_xxmi, detected_at, user_set) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT(game) DO UPDATE SET game_dir = excluded.game_dir, importer_dir = excluded.importer_dir, mods_dir = excluded.mods_dir,
           via_xxmi = excluded.via_xxmi, detected_at = excluded.detected_at, user_set = excluded.user_set",
        params![id, clean(&p.game_dir), clean(&p.importer_dir), mods, p.via_xxmi as i64, crate::db::now(), by_user as i64],
    )?;
    crate::watch::resync();
    crate::launch::note_other_exes(db);
    Ok(())
}

fn not_set_up(id: &str, what: &str) -> Error {
    let name = def(id).map(|g| g.name).unwrap_or(id);
    Error::NotSetUp(format!("{name} has no {what} yet. Settings, Games installs the mod loader or finds the folder"))
}

/// The game's Mods folder. Every area uses this. A missing one is made again only when its importer folder is still
/// there with its d3dx.ini (a fresh loader install). Otherwise the folder was moved, deleted or sits on a drive that
/// isn't plugged in, so this says so and keeps the saved path, instead of making an empty folder that reads as
/// "no mods". With no loader folder either, it names the loader folder like `importer_dir` does, so two calls that
/// fail together show one toast: installing the loader gives the game its Mods folder too.
pub fn mods_dir(db: &Db, id: &str) -> Result<PathBuf> {
    let p = paths(db, id)?;
    let missing = if p.importer_dir.is_none() { "mod loader folder" } else { "Mods folder" };
    let dir = p.mods_dir.as_deref().map(PathBuf::from).ok_or_else(|| not_set_up(id, missing))?;
    if dir.is_dir() { return Ok(dir); }
    if loader_there(&dir) && std::fs::create_dir(&dir).is_ok() { return Ok(dir); }
    Err(mods_gone(id, &dir))
}

/// The missing Mods folder sat right inside a loader folder that still has its d3dx.ini, so it can be made again. A Mods
/// folder picked somewhere else (D:\ZZZ Mods) is never remade: it was moved or deleted, and an empty one would wipe the
/// library on the next scan.
fn loader_there(mods: &Path) -> bool {
    mods.parent().is_some_and(|p| p.join("d3dx.ini").is_file() || p.join(crate::paks::HOME_NOTE).is_file())
}

/// The Mods folder is saved but isn't on disk. Worded so the message gets its "Mods folders" button (lib/places.ts).
pub(crate) fn mods_gone(id: &str, dir: &Path) -> Error {
    let name = def(id).map(|g| g.name).unwrap_or(id);
    Error::NotSetUp(format!("{name} has no Mods folder at {} right now. If it's on a drive that isn't plugged in, plug it in. Otherwise pick it again, or install the mod loader again", dir.display()))
}

/// The saved Mods folder isn't on disk and `mods_dir` won't make it again.
pub fn mods_missing(p: &GamePaths) -> bool {
    p.mods_dir.as_deref().map(Path::new).is_some_and(|m| !m.is_dir() && !loader_there(m))
}

/// The importer folder (d3dx.ini, d3dx_user.ini, Mods, ShaderFixes). Falls back to the Mods folder's parent.
pub fn importer_dir(db: &Db, id: &str) -> Result<PathBuf> {
    let p = paths(db, id)?;
    let imp = match (&p.importer_dir, &p.mods_dir) {
        (Some(i), _) => PathBuf::from(i),
        (None, m) => m.as_ref().and_then(|m| PathBuf::from(m).parent().map(|x| x.to_path_buf())).ok_or_else(|| not_set_up(id, "mod loader folder"))?,
    };
    // saved mod options in d3dx_user.ini are named after the Mods folder's path from here
    if let Some(m) = &p.mods_dir { crate::ini::note_mods_dir(&imp, std::path::Path::new(m)); }
    Ok(imp)
}

/// The game's own install folder.
pub fn game_dir(db: &Db, id: &str) -> Result<PathBuf> {
    paths(db, id)?.game_dir.map(PathBuf::from).ok_or_else(|| not_set_up(id, "game folder"))
}

/// (mods, enabled) from LIBRARY's `mods` table; zeros when the table isn't there yet.
fn mod_counts(db: &Db, id: &str) -> (u32, u32) {
    db.conn.query_row(
        "SELECT COUNT(*), COALESCE(SUM(CASE WHEN json_extract(data, '$.enabled') THEN 1 ELSE 0 END), 0) FROM mods WHERE game = ?1",
        [id], |r| Ok((r.get::<_, i64>(0)? as u32, r.get::<_, i64>(1)? as u32)),
    ).unwrap_or((0, 0))
}

/// Every game in the registry with what this PC has. Cheap: one process snapshot, XXMI's config from a cache, no
/// disk scanning beyond `exists` checks, no network.
pub fn list(db: &Db) -> Result<Vec<GameState>> {
    let running = crate::launch::running_games();
    let root = db.setting("xxmi.root")?.filter(|s| !s.is_empty());
    let xxmi = crate::xxmi::status_cached(root.as_deref());
    let mut out = Vec::new();
    for g in GAMES {
        let p = paths(db, g.id)?;
        let shown: Option<i64> = db.conn.query_row("SELECT shown FROM game_paths WHERE game = ?1", [g.id], |r| r.get(0)).optional()?.flatten();
        let imp = if p.via_xxmi { xxmi.as_ref().and_then(|x| x.importers.iter().find(|i| i.code.eq_ignore_ascii_case(g.importer))) } else { None };
        let (mod_count, enabled_count) = mod_counts(db, g.id);
        out.push(GameState {
            id: g.id.into(), name: g.name.into(), short: g.short.into(), importer: g.importer.into(), xxmi: g.xxmi, gamebanana_id: g.gamebanana_id,
            gb_character_category: g.gb_character_category,
            accent: g.accent.into(), theme: g.theme.into(),
            installed: p.game_dir.as_ref().is_some_and(|d| PathBuf::from(d).exists()),
            shown: shown.map(|s| s != 0).unwrap_or(p.mods_dir.is_some()
                || (SHOW_INSTALLED.contains(&g.id) && p.game_dir.as_ref().is_some_and(|d| PathBuf::from(d).exists()))),
            loader_url: crate::remote_games::loader_url(g.id),
            loader_seen: p.game_dir.as_deref().and_then(|d| crate::paks::loader_name(db, g, Path::new(d))),
            loader_own: crate::paks::own_loader(db, g.id),
            importer_version: imp.and_then(|i| i.deployed_version.clone()),
            importer_latest: imp.and_then(|i| i.latest_version.clone()),
            importer_updates: imp.is_some() && xxmi.as_ref().is_some_and(|x| x.auto_update) && !crate::launch::starts_direct(db, g.id),
            running: running.contains(&g.id),
            hung: crate::launch::stop::hung(g.id),
            now: crate::launch::loaded::now(g.id),
            mod_count, enabled_count,
            reload_key: if g.paks() { String::new() } else { crate::devtools::reload_key(db, g.id).name },
            mods_missing: mods_missing(&p),
            game_dir: p.game_dir, importer_dir: p.importer_dir, mods_dir: p.mods_dir, via_xxmi: p.via_xxmi,
            ..Default::default()
        });
    }
    Ok(out)
}

/// What one detection pass found for a game.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Found {
    pub game: &'static str,
    pub game_dir: Option<PathBuf>,
    pub importer_dir: Option<PathBuf>,
    pub via_xxmi: bool,
}

/// Look for every game: XXMI Launcher's config first (importer folders, game folders), then launcher folders and
/// registry keys. Saves what it finds, never overwriting a folder the user picked by hand unless that folder no
/// longer exists. Returns the new `list`.
pub fn detect(db: &Db) -> Result<Vec<GameState>> {
    let root = db.setting("xxmi.root")?.filter(|s| !s.is_empty());
    let found = discover(root.as_deref());
    apply(db, &found)?;
    list(db)
}

/// The disk and registry part of `detect`, without the database (so callers can hold the lock only for `apply`).
pub fn discover(xxmi_root: Option<&str>) -> Vec<Found> {
    let mut out: Vec<Found> = Vec::new();
    if let Ok(st) = crate::xxmi::status(xxmi_root) {
        for imp in &st.importers {
            let Some(game) = imp.game.as_deref().and_then(def) else { continue };
            // a loader folder has its d3dx.ini: one left with only Mods in it was uninstalled
            let dir = imp.importer_dir.as_ref().map(PathBuf::from).filter(|d| d.join("d3dx.ini").is_file());
            let gdir = imp.game_folder.as_ref().map(PathBuf::from).filter(|d| d.is_dir());
            if dir.is_none() && gdir.is_none() { continue; }
            out.push(Found { game: game.id, game_dir: gdir, importer_dir: dir, via_xxmi: true });
        }
    }
    // a sandbox copy (sandbox.rs) sees only what is in its folder. One without made-up launchers has all its games by then
    if let Some(sb) = crate::sandbox::root() { sandbox_games(&sb, &mut out); if !launchers_in(&sb) { return out; } }
    let mui = registry_exe_folders();
    let epic = epic_paths();
    let procs = crate::launch::processes();
    for g in GAMES {
        let have = out.iter().any(|f| f.game == g.id && f.game_dir.is_some());
        if have { continue; }
        let mut cands: Vec<PathBuf> = Vec::new();
        if matches!(g.id, "gi" | "hsr" | "zzz" | "hi3" | "pp") {
            cands.extend(hoyoplay_paths());
            cands.extend(default_dirs(g, &[r"C:\Program Files\HoYoPlay\games", r"C:\Program Files\miHoYo Launcher\games"]));
        }
        if g.id == "ww" { cands.extend(kuro_paths()); cands.extend(default_dirs(g, &[r"C:\Program Files\Wuthering Waves", r"C:\Wuthering Waves", r"D:\Wuthering Waves"])); }
        if g.id == "ef" { cands.extend(gryphlink_paths(g)); cands.extend(default_dirs(g, &[r"C:\Program Files\GRYPHLINK\games", r"D:\GRYPHLINK\games"])); }
        if g.id == "sp" {
            cands.extend(uninstall_folders("Silver Palace", "SilverPalaceLauncher"));
            let drives = [r"C:\Program Files", r"C:\Program Files (x86)", r"C:", r"C:\Games", r"D:", r"D:\Games", r"D:\Program Files", r"E:", r"E:\Games"];
            cands.extend(drives.iter().flat_map(|d| ["SilverPalaceLauncherGlobal", "SilverPalaceGamesGlobal", "SilverPalaceLauncherCN", "SilverPalaceLauncherBilibili", r"Epic Games\SilverPalaceLauncherEpic", "Silver Palace"].map(|n| PathBuf::from(format!(r"{d}\{n}")))).filter(|_| cfg!(windows)));
        }
        if g.id == "nte" {
            cands.extend(uninstall_folders("Neverness To Everness", "NTE"));
            let drives = [r"C:\Program Files", r"C:\Program Files (x86)", r"C:", r"C:\Games", r"D:", r"D:\Games", r"D:\Program Files", r"E:", r"E:\Games"];
            cands.extend(drives.iter().flat_map(|d| g.folder_names.iter().map(move |n| PathBuf::from(format!(r"{d}\{n}")))).filter(|_| cfg!(windows)));
        }
        for exe in g.exe_names { cands.extend(folders_from_value_names(&mui, exe)); }
        if g.paks() { cands.extend(crate::migrate::game_folders(g.id)); }
        // on Linux the anime game launchers keep each game in a folder of their own, outside the prefix
        cands.extend(crate::wine::anime_launcher_games());
        cands.retain(|c| crate::sandbox::allows(c));
        // a Steam copy may keep the game a folder further down, beside the launcher Steam starts, and an Epic copy of a
        // HoYoverse game sits in `games\<game folder>` under the folder Epic installed
        let steam = g.steam_app.map(steam_app_dirs).unwrap_or_default();
        let found = cands.into_iter().find_map(|c| find_game_dir(g, &c))
            // running from a place nothing else names: starting the game once is all the player has to do
            .or_else(|| crate::launch::running_from(&procs, g.id).iter().find_map(|exe| above(g, exe)))
            .or_else(|| steam.iter().chain(&epic).filter(|c| crate::sandbox::allows(c)).find_map(|c| find_game_dir_deep(g, c)))
            .filter(|d| crate::sandbox::allows(d));
        let Some(dir) = found else { continue };
        match out.iter_mut().find(|f| f.game == g.id) {
            Some(f) => f.game_dir = Some(dir),
            None => out.push(Found { game: g.id, game_dir: Some(dir), importer_dir: None, via_xxmi: false }),
        }
    }
    out
}

/// The sandbox has made-up launchers (fixtures.rs), so its games are found the way they are on a real PC.
fn launchers_in(sandbox: &Path) -> bool { cfg!(windows) && registry::file(sandbox).is_file() }

/// The community loaders under a sandbox's `Loaders` and, without made-up launchers, the game folders under its `Games`
/// (fixtures.rs layout).
fn sandbox_games(root: &Path, out: &mut Vec<Found>) {
    let known = launchers_in(root);
    for g in GAMES {
        let loader = (!g.xxmi).then(|| crate::fixtures::loader_dir(root, g.id)).filter(|d| d.join("d3dx.ini").is_file());
        let have = out.iter().any(|f| f.game == g.id && f.game_dir.is_some());
        let dir = if have || known { None } else { find_game_dir_deep(g, &root.join("Games")) };
        if dir.is_none() && loader.is_none() { continue; }
        match out.iter_mut().find(|f| f.game == g.id) {
            Some(f) => { if dir.is_some() { f.game_dir = dir; } }
            None => out.push(Found { game: g.id, game_dir: dir, importer_dir: loader, via_xxmi: false }),
        }
    }
}

/// Put right a loader folder saved as XXMI's program folder, which holds no loader. Also at the app's start, which
/// doesn't look for games again while one has its Mods folder.
pub fn mend(db: &Db) -> Result<()> {
    for g in GAMES.iter().filter(|g| g.xxmi) {
        let old = paths(db, g.id)?;
        let Some(dir) = old.importer_dir.clone() else { continue };
        if in_xxmi(g, Path::new(&dir)).is_some_and(|(_, loader)| !same_folder(&dir, &loader.to_string_lossy())) {
            if let Err(e) = save_paths(db, g.id, &old) { crate::logs::warn(format!("{}: couldn't put the mod loader folder right: {e}", g.id)); }
        }
    }
    Ok(())
}

/// Save a detection pass. A folder the user picked stays while it exists; detected folders are refreshed.
pub fn apply(db: &Db, found: &[Found]) -> Result<()> {
    let exists = |s: &Option<String>| s.as_ref().is_some_and(|p| PathBuf::from(p).exists());
    let text = |p: &Option<PathBuf>| p.as_ref().map(|p| p.to_string_lossy().into_owned());
    mend(db)?;
    for f in found {
        if db.setting(&let_go(f.game))?.as_deref() == Some("1") { continue; }
        let old = paths(db, f.game)?;
        let by_user = user_set(db, f.game)?;
        let keep_game = exists(&old.game_dir) && (by_user || f.game_dir.is_none());
        let keep_importer = exists(&old.importer_dir) && (by_user || f.importer_dir.is_none());
        let new = GamePaths {
            game_dir: if keep_game { old.game_dir.clone() } else { text(&f.game_dir).or(old.game_dir.clone().filter(|_| exists(&old.game_dir))) },
            importer_dir: if keep_importer { old.importer_dir.clone() } else { text(&f.importer_dir) },
            mods_dir: if keep_importer || def(f.game).is_some_and(|g| g.paks()) { old.mods_dir.clone() } else { None },
            via_xxmi: if keep_importer { old.via_xxmi } else { f.via_xxmi && f.importer_dir.is_some() },
        };
        let changed = new.game_dir != old.game_dir || new.importer_dir != old.importer_dir || (new.mods_dir.is_some() && new.mods_dir != old.mods_dir)
            || (new.importer_dir.is_some() && new.via_xxmi != old.via_xxmi);
        if !changed { continue; }
        let still_user = by_user && (keep_game || keep_importer);
        write_paths(db, f.game, &new, still_user)?;
    }
    Ok(())
}

/// The folder with the game's exe that `at` lies in: an Unreal game runs from a program up to six folders further down.
fn above(g: &GameDef, at: &Path) -> Option<PathBuf> {
    at.ancestors().skip(1).take(7).find(|d| g.exe_names.iter().any(|e| d.join(e).is_file())).map(Path::to_path_buf)
}

/// Something dropped on gachamod to say where a game is: its shortcut, its exe, or a folder around it (a launcher's
/// folder brings each game in it). The folders are saved as if they had been picked by hand. Returns the games.
pub fn adopt(db: &Db, dropped: &Path) -> Result<Vec<&'static str>> {
    let lnk = dropped.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk"));
    let at = if lnk { crate::shortcuts::target(dropped) } else { Some(dropped.to_path_buf()) };
    let mut found = Vec::new();
    if let Some(at) = at {
        let dir = if at.is_file() { at.parent().map(Path::to_path_buf).unwrap_or_default() } else { at.clone() };
        for g in GAMES {
            let Some(home) = above(g, &at).or_else(|| find_game_dir_deep(g, &dir)) else { continue };
            save_paths(db, g.id, &GamePaths { game_dir: Some(home.to_string_lossy().into_owned()), ..paths(db, g.id)? })?;
            found.push(g.id);
        }
    }
    if found.is_empty() { return Err(Error::Invalid("That isn't a game gachamod knows, or a shortcut to one".into())); }
    Ok(found)
}

/// The folder that holds the game's exe: `dir` itself, or a child or grandchild named like the game's folder.
pub fn find_game_dir(g: &GameDef, dir: &Path) -> Option<PathBuf> {
    let ok = |d: &Path| g.exe_names.iter().any(|e| d.join(e).is_file());
    if ok(dir) { return Some(dir.to_path_buf()); }
    // an Unreal game's exe sits up to six folders down, and the folder around it is often the one picked
    if g.paks() { if let Some(up) = dir.ancestors().skip(1).take(6).find(|d| ok(d)) { return Some(up.to_path_buf()); } }
    for name in g.folder_names {
        let d = dir.join(name);
        if ok(&d) { return Some(d); }
    }
    let kids = std::fs::read_dir(dir).ok()?;
    for k in kids.flatten().take(40) {
        let p = k.path();
        if p.is_dir() && ok(&p) { return Some(p); }
    }
    None
}

/// Like find_game_dir, and also one folder further down.
pub fn find_game_dir_deep(g: &GameDef, dir: &Path) -> Option<PathBuf> {
    find_game_dir(g, dir).or_else(|| {
        std::fs::read_dir(dir).ok()?.flatten().take(40).map(|k| k.path()).filter(|p| p.is_dir()).find_map(|p| find_game_dir(g, &p))
    })
}

/// The game's folder names under each of `bases`, the folders a launcher installs into unless told otherwise. On
/// Linux each base is looked for in every prefix.
fn default_dirs(g: &GameDef, bases: &[&str]) -> Vec<PathBuf> {
    let under = |b: PathBuf| g.folder_names.iter().map(move |n| b.join(n));
    if cfg!(windows) { return bases.iter().flat_map(|b| under(PathBuf::from(b))).collect(); }
    crate::wine::prefixes().iter().flat_map(|p| bases.iter().filter_map(move |b| crate::wine::to_host(b, Some(p)))).flat_map(under).collect()
}

/// `"installPath":"..."` and `"persistentInstallPath":"..."` values in HoYoPlay's gamedata.dat (a binary store with
/// JSON inside).
pub fn parse_hoyoplay(data: &[u8]) -> Vec<PathBuf> {
    let text = String::from_utf8_lossy(data);
    let mut out: Vec<PathBuf> = Vec::new();
    for key in ["\"installPath\":\"", "\"persistentInstallPath\":\""] {
        let mut rest = text.as_ref();
        while let Some(i) = rest.find(key) {
            rest = &rest[i + key.len()..];
            let mut end = 0;
            let b = rest.as_bytes();
            while end < b.len() && b[end] != b'"' { end += if b[end] == b'\\' { 2 } else { 1 }; }
            let raw = &rest[..end.min(rest.len())];
            if let Ok(s) = serde_json::from_str::<String>(&format!("\"{raw}\"")) {
                let p = PathBuf::from(s);
                if !p.as_os_str().is_empty() && !out.contains(&p) { out.push(p); }
            }
        }
    }
    out
}

/// A folder a launcher wrote in its settings, as a path on this system: on Linux the launcher runs in a prefix and
/// writes Windows paths (wine.rs).
fn launcher_path(p: PathBuf, prefix: Option<&Path>) -> Option<PathBuf> {
    if cfg!(windows) { return Some(p); }
    crate::wine::to_host(&p.to_string_lossy(), prefix)
}

fn hoyoplay_paths() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for (appdata, prefix) in crate::wine::roaming_dirs() {
        // HoYoPlay keeps its data under Cognosphere, the CN launcher (米哈游启动器) under miHoYo
        let bases = [appdata.join("Cognosphere").join("HYP"), appdata.join("miHoYo").join("HYP")];
        out.extend(bases.into_iter().flat_map(|b| walkdir::WalkDir::new(b).max_depth(4).into_iter().flatten())
            .filter(|e| e.file_name().eq_ignore_ascii_case("gamedata.dat"))
            .filter_map(|e| std::fs::read(e.path()).ok())
            .flat_map(|d| parse_hoyoplay(&d)).filter_map(|p| launcher_path(p, prefix.as_deref())));
    }
    out
}

/// The `path` in Kuro's kr_starter_game.json.
pub fn parse_kuro(text: &str) -> Option<PathBuf> {
    let v: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    v.get("path").and_then(|p| p.as_str()).filter(|s| !s.trim().is_empty()).map(PathBuf::from)
}

fn kuro_paths() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for (appdata, prefix) in crate::wine::roaming_dirs() {
        out.extend(walkdir::WalkDir::new(appdata.join("KRLauncher")).max_depth(5).into_iter().flatten()
            .filter(|e| e.file_name().eq_ignore_ascii_case("kr_starter_game.json"))
            .filter_map(|e| std::fs::read_to_string(e.path()).ok())
            .filter_map(|t| parse_kuro(&t)).filter_map(|p| launcher_path(p, prefix.as_deref())));
    }
    out
}

/// Library folders in Steam's libraryfolders.vdf (`"path"  "D:\\SteamLibrary"`).
pub fn parse_vdf_paths(text: &str) -> Vec<PathBuf> { vdf_values(text, "path").into_iter().map(PathBuf::from).collect() }

/// Every value of `key` in a Valve KeyValues text, unescaped.
pub fn vdf_values(text: &str, key: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let toks = vdf_tokens(line);
        if toks.len() >= 2 && toks[0].eq_ignore_ascii_case(key) { out.push(toks[1].clone()); }
    }
    out
}

fn vdf_tokens(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '"' { continue; }
        let mut s = String::new();
        while let Some(c) = chars.next() {
            match c {
                '\\' => { if let Some(n) = chars.next() { s.push(match n { 'n' => '\n', 't' => '\t', o => o }); } }
                '"' => break,
                o => s.push(o),
            }
        }
        out.push(s);
    }
    out
}

fn steam_root() -> Option<PathBuf> {
    if !cfg!(windows) { return crate::wine::home().and_then(|h| crate::wine::steam_roots(&h).into_iter().next()); }
    if let Some(p) = registry::open(Hive::User, r"Software\Valve\Steam").and_then(|k| k.text("SteamPath")) { return Some(PathBuf::from(p.replace('/', "\\"))); }
    let p = PathBuf::from(r"C:\Program Files (x86)\Steam");
    (crate::sandbox::allows(&p) && p.exists()).then_some(p)
}

/// The folder is in a Steam library (`...\steamapps\common\...`).
pub fn in_steam_library(dir: &Path) -> bool { dir.to_string_lossy().to_lowercase().contains("steamapps") }

/// steam.exe, when Steam is installed. On Linux, the `steam` command.
pub fn steam_exe() -> Option<PathBuf> {
    if cfg!(windows) { steam_root().map(|r| r.join("steam.exe")).filter(|p| p.is_file()) } else { crate::wine::on_path("steam") }
}

fn steam_app_dirs(app: u32) -> Vec<PathBuf> {
    let Some(root) = steam_root() else { return vec![] };
    let mut libs = vec![root.clone()];
    if let Ok(t) = std::fs::read_to_string(root.join("steamapps").join("libraryfolders.vdf")) {
        for p in parse_vdf_paths(&t) { if !libs.contains(&p) { libs.push(p); } }
    }
    libs.into_iter().filter_map(|lib| {
        let manifest = std::fs::read_to_string(lib.join("steamapps").join(format!("appmanifest_{app}.acf"))).ok()?;
        let dir = vdf_values(&manifest, "installdir").into_iter().next()?;
        Some(lib.join("steamapps").join("common").join(dir))
    }).collect()
}

/// The `InstallLocation` of an Epic Games Launcher manifest (`*.item`, JSON).
pub fn parse_epic_manifest(text: &str) -> Option<PathBuf> {
    let v: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    v.get("InstallLocation").and_then(|p| p.as_str()).map(str::trim).filter(|s| !s.is_empty()).map(PathBuf::from)
}

/// Epic's name for the copy of a game it installed into `game_dir` or a folder around it, for a link that starts it.
pub(crate) fn epic_app(game_dir: &Path) -> Option<String> {
    epic_manifests().iter().find_map(|t| holds(&parse_epic_manifest(t)?, game_dir).then(|| epic_app_name(t)).flatten())
}
/// `game_dir` is `at` or a folder in it.
fn holds(at: &Path, game_dir: &Path) -> bool {
    game_dir.ancestors().any(|d| d.to_string_lossy().trim_end_matches(['/', '\\']).eq_ignore_ascii_case(at.to_string_lossy().trim_end_matches(['/', '\\'])))
}

/// The same for a copy that Heroic Games Launcher installed from Epic's store.
pub(crate) fn heroic_app(game_dir: &Path) -> Option<String> { heroic_games().into_iter().find(|(_, at)| holds(at, game_dir)).map(|(app, _)| app) }

/// What Heroic installed from Epic's store, from the list it keeps (Legendary's installed.json): Epic's name and the folder.
fn heroic_games() -> Vec<(String, PathBuf)> {
    let list = Path::new("heroic").join("legendaryConfig").join("legendary").join("installed.json");
    let at: Vec<PathBuf> = if cfg!(windows) { crate::wine::roaming_dirs().into_iter().map(|(d, _)| d).collect() }
        else { crate::wine::home().into_iter().flat_map(|h| [h.join(".config"), h.join(".var/app/com.heroicgameslauncher.hgl/config")]).collect() };
    at.into_iter().filter_map(|d| std::fs::read_to_string(d.join(&list)).ok()).flat_map(|t| parse_heroic(&t)).collect()
}
fn parse_heroic(text: &str) -> Vec<(String, PathBuf)> {
    let v: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap_or_default();
    v.as_object().into_iter().flatten().filter_map(|(k, g)| {
        let app = g["app_name"].as_str().filter(|s| !s.is_empty()).unwrap_or(k);
        let at = g["install_path"].as_str().map(str::trim).filter(|s| !s.is_empty())?;
        (g["is_dlc"] != true && plain_name(app)).then(|| (app.to_string(), PathBuf::from(at)))
    }).collect()
}
/// An app name that can go into a link.
fn plain_name(s: &str) -> bool { !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') }

fn epic_app_name(manifest: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(manifest.trim_start_matches('\u{feff}')).ok()?;
    v.get("AppName").and_then(|p| p.as_str()).filter(|s| plain_name(s)).map(str::to_string)
}

/// Every folder the Epic Games Launcher installed a game into, from its manifests in
/// `%ProgramData%\Epic\EpicGamesLauncher\Data\Manifests` (Windows only), and the ones Heroic installed.
fn epic_paths() -> Vec<PathBuf> { epic_manifests().iter().filter_map(|t| parse_epic_manifest(t)).chain(heroic_games().into_iter().map(|(_, at)| at)).collect() }

fn epic_manifests() -> Vec<String> {
    if !cfg!(windows) { return Vec::new(); }
    let Some(data) = crate::sandbox::env_dir("ProgramData") else { return Vec::new() };
    let dir = data.join("Epic").join("EpicGamesLauncher").join("Data").join("Manifests");
    let Ok(items) = std::fs::read_dir(dir) else { return Vec::new() };
    items.flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("item")))
        .filter_map(|p| std::fs::read_to_string(p).ok()).collect()
}

/// Install folders Windows lists under Installed apps for programs with `name` in theirs, or whose key starts with `key`.
pub(crate) fn uninstall_folders(name: &str, key: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let (name, key) = (name.to_lowercase(), key.to_lowercase());
    for (hive, at) in [
        (Hive::Machine, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
        (Hive::Machine, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
        (Hive::User, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
    ] {
        let Some(list) = registry::open(hive, at) else { continue };
        for (own, app) in list.subs().into_iter().filter_map(|k| { let a = list.sub(&k)?; Some((k.to_lowercase(), a)) }) {
            let text = |v: &str| app.text(v).map(|s| s.trim().trim_matches('"').to_string()).filter(|s| !s.is_empty());
            if !own.starts_with(&key) && !text("DisplayName").is_some_and(|n| n.to_lowercase().contains(&name)) { continue; }
            if let Some(d) = text("InstallLocation") { out.push(PathBuf::from(d)); }
            // "C:\...\Launcher.exe,0"
            if let Some(d) = text("DisplayIcon").and_then(|i| Path::new(i.split(',').next()?).parent().map(Path::to_path_buf)) { out.push(d); }
        }
    }
    out
}

/// The folders GRYPHLINK's launcher says it is in.
fn gryphlink_homes() -> Vec<PathBuf> {
    let Some(k) = registry::open(Hive::User, r"Software\GRYPHLINK\Launcher") else { return Vec::new() };
    k.subs().iter().filter_map(|sub| k.sub(sub)?.text("install_path")).map(PathBuf::from).collect()
}

fn gryphlink_paths(g: &GameDef) -> Vec<PathBuf> {
    gryphlink_homes().iter().flat_map(|p| g.folder_names.iter().map(move |n| p.join("games").join(n))).collect()
}

/// The GRYPHLINK launcher that installed Endfield in `game_dir` (`<launcher>\games\EndField Game`), or the one the
/// registry or the usual folders name.
pub fn gryphlink_launcher(game_dir: &Path) -> Option<PathBuf> {
    let mut cands: Vec<PathBuf> = game_dir.parent().and_then(Path::parent).map(|p| p.join("Launcher.exe")).into_iter().collect();
    cands.extend(gryphlink_homes().into_iter().map(|p| p.join("Launcher.exe")));
    for base in [r"C:\Program Files", r"C:\Program Files (x86)"] {
        cands.push(Path::new(base).join("GRYPHLINK").join("Launcher.exe"));
        cands.push(Path::new(base).join("Hypergryph Launcher").join("Launcher.exe"));
    }
    cands.into_iter().find(|p| crate::sandbox::allows(p) && p.is_file())
}

/// Where Windows notes the programs this user ran, by their full paths.
pub(crate) const RAN: &str = r"SOFTWARE\Classes\Local Settings\Software\Microsoft\Windows\Shell\MuiCache";

/// Value names from Windows' MuiCache and FeatureUsage keys: full exe paths of programs this user ran.
fn registry_exe_folders() -> Vec<String> {
    [
        RAN,
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FeatureUsage\AppSwitched",
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FeatureUsage\ShowJumpView",
    ].iter().filter_map(|path| registry::open(Hive::User, path)).flat_map(|k| k.names()).collect()
}

/// The programs this account ran whose file name `fits`, by their full paths.
pub(crate) fn ran(fits: impl Fn(&str) -> bool) -> Vec<PathBuf> {
    registry_exe_folders().iter().filter_map(|n| {
        let end = n.to_ascii_lowercase().find(".exe")? + 4;
        Some(PathBuf::from(n.get(..end)?)).filter(|p| p.file_name().is_some_and(|f| fits(&f.to_string_lossy())))
    }).collect()
}

/// Folders holding `exe` from registry value names like `D:\Games\Genshin Impact Game\GenshinImpact.exe.FriendlyAppName`.
pub fn folders_from_value_names(names: &[String], exe: &str) -> Vec<PathBuf> {
    let needle = format!("\\{}", exe.to_lowercase());
    let mut out: Vec<PathBuf> = Vec::new();
    for n in names {
        let lower = n.to_lowercase();
        let Some(i) = lower.find(&needle) else { continue };
        // the exe name must end there (not "GenshinImpact.exe2")
        let after = &lower[i + needle.len()..];
        if !(after.is_empty() || after.starts_with('.')) { continue; }
        let p = PathBuf::from(&n[..i]);
        if !out.contains(&p) { out.push(p); }
    }
    out
}

/// Show or hide a game in the rail.
pub fn set_shown(db: &Db, id: &str, shown: bool) -> Result<()> {
    require_def(id)?;
    db.conn.execute("INSERT INTO game_paths (game, shown) VALUES (?1, ?2) ON CONFLICT(game) DO UPDATE SET shown = excluded.shown", params![id, shown as i64])?;
    crate::watch::resync();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gachamod-games-{name}-{}-{}", std::process::id(), crate::db::now()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_dropped_exe_or_folder_says_where_the_game_is() {
        let root = temp("adopt");
        let gi = root.join("HoYoPlay").join("games").join("Genshin Impact Game");
        let ww = root.join("Kuro").join("Wuthering Waves Game");
        let deep = ww.join("Client").join("Binaries").join("Win64");
        std::fs::create_dir_all(&gi).unwrap();
        std::fs::create_dir_all(&deep).unwrap();
        for exe in [gi.join("GenshinImpact.exe"), ww.join("Wuthering Waves.exe"), deep.join("Client-Win64-Shipping.exe")] { std::fs::write(exe, b"").unwrap(); }
        let db = Db::memory().unwrap();
        let home = |id: &str| paths(&db, id).unwrap().game_dir.map(PathBuf::from);
        // a launcher's folder, as its shortcut leads to
        assert_eq!(adopt(&db, &root.join("HoYoPlay")).unwrap(), ["gi"]);
        assert_eq!(home("gi"), Some(gi));
        // the program that really runs, deep in the game's folder
        assert_eq!(adopt(&db, &deep.join("Client-Win64-Shipping.exe")).unwrap(), ["ww"]);
        assert_eq!(home("ww"), Some(ww));
        assert!(adopt(&db, &root.join("gone.lnk")).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn reads_hoyoplay_paths_from_binary_data() {
        let mut data = vec![0x67u8, 0x29, 0, 0, 0xff, 0xff];
        data.extend_from_slice(br#"bh3_global{"gameBiz":"bh3_global","installPath":"C:\\Program Files\\HoYoPlay\\games\\Honkai Impact 3rd game","isCreateShortcut":false}"#);
        data.extend_from_slice(&[0xd3, 0x08]);
        data.extend_from_slice(br#"{"gameBiz":"nap_global","installPath":"","persistentInstallPath":"D:\\Games\\ZenlessZoneZero Game"}"#);
        let p = parse_hoyoplay(&data);
        assert_eq!(p, vec![PathBuf::from(r"C:\Program Files\HoYoPlay\games\Honkai Impact 3rd game"), PathBuf::from(r"D:\Games\ZenlessZoneZero Game")]);
    }

    #[test]
    fn a_missing_mods_folder_is_made_again_only_next_to_its_loader() {
        let db = Db::memory().unwrap();
        let imp = temp("mods-gone").join("ZZMI");
        std::fs::create_dir_all(&imp).unwrap();
        let mods = imp.join("Mods");
        save_paths(&db, "zzz", &GamePaths { importer_dir: Some(imp.to_string_lossy().into()), mods_dir: Some(mods.to_string_lossy().into()), ..Default::default() }).unwrap();
        // no d3dx.ini: the loader is gone, so nothing is made and the saved path stays
        assert!(matches!(mods_dir(&db, "zzz"), Err(Error::NotSetUp(m)) if m.contains("no Mods folder at")));
        assert!(!mods.exists());
        assert!(list(&db).unwrap().iter().find(|g| g.id == "zzz").is_some_and(|g| g.mods_missing && g.mods_dir.is_some()));
        std::fs::write(imp.join("d3dx.ini"), "").unwrap();
        assert!(!list(&db).unwrap().iter().find(|g| g.id == "zzz").unwrap().mods_missing);
        assert_eq!(mods_dir(&db, "zzz").unwrap(), mods);
        assert!(mods.is_dir());
        // a Mods folder picked outside the loader folder is reported missing, never remade, even with the loader fine
        let elsewhere = imp.parent().unwrap().join("ZZZ Mods");
        save_paths(&db, "zzz", &GamePaths { importer_dir: Some(imp.to_string_lossy().into()), mods_dir: Some(elsewhere.to_string_lossy().into()), ..Default::default() }).unwrap();
        assert!(mods_dir(&db, "zzz").is_err());
        assert!(!elsewhere.exists());
        assert!(list(&db).unwrap().iter().find(|g| g.id == "zzz").unwrap().mods_missing);
        let _ = std::fs::remove_dir_all(imp.parent().unwrap());
    }

    #[test]
    fn a_folder_around_the_game_saves_the_one_with_the_exe() {
        let db = Db::memory().unwrap();
        let base = temp("around");
        let game = base.join("HoYo").join("ZenlessZoneZero Game");
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(game.join("ZenlessZoneZero.exe"), "").unwrap();
        let pick = |d: &Path| { save_paths(&db, "zzz", &GamePaths { game_dir: Some(d.to_string_lossy().into()), ..Default::default() }).unwrap(); paths(&db, "zzz").unwrap().game_dir.map(PathBuf::from) };
        assert_eq!(pick(&base), Some(game.clone()));
        assert_eq!(pick(&base.join("HoYo")), Some(game.clone()));
        assert_eq!(pick(&game), Some(game.clone()));
        // no game in it: refused by the exe's name, and the folder saved before stays
        let empty = base.join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        let folders = |game: &Path, loader: Option<&Path>| GamePaths { game_dir: Some(game.to_string_lossy().into()), importer_dir: loader.map(|l| l.to_string_lossy().into()), ..Default::default() };
        let no = save_paths(&db, "zzz", &folders(&empty, None)).unwrap_err().to_string();
        assert!(no.contains("ZenlessZoneZero.exe") && no.contains("Zenless Zone Zero"), "{no}");
        assert_eq!(paths(&db, "zzz").unwrap().game_dir.map(PathBuf::from), Some(game.clone()));
        // a client whose exe has another name, which the player set in Launch options
        std::fs::write(empty.join("ZZZ CN.exe"), b"MZ").unwrap();
        db.set_setting_json("zzz.launch", &crate::launch::LaunchConfig { via: "direct".into(), custom_exe: Some("ZZZ CN.exe".into()), ..Default::default() }).unwrap();
        save_paths(&db, "zzz", &folders(&empty, None)).unwrap();
        save_paths(&db, "zzz", &folders(&game, None)).unwrap();
        db.set_setting_json("zzz.launch", &crate::launch::LaunchConfig::default()).unwrap();
        // the saved one comes along with another folder's edit, whether the game is still in it or not
        std::fs::remove_file(game.join("ZenlessZoneZero.exe")).unwrap();
        save_paths(&db, "zzz", &folders(&game, Some(&empty))).unwrap();
        let now = paths(&db, "zzz").unwrap();
        assert_eq!((now.game_dir.map(PathBuf::from), now.importer_dir.map(PathBuf::from)), (Some(game), Some(empty)));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The message for a folder without the game says only what the player can do. Where gachamod starts the game itself,
    /// that is picking the exe too, for a copy whose exe has another name: Play starts that one then. XXMI Launcher picks
    /// the exe of the games it manages.
    #[test]
    fn a_copy_with_another_exe_name_is_picked_by_its_exe() {
        let db = Db::memory().unwrap();
        let base = temp("by-exe");
        let copy = base.join("PGR CN");
        std::fs::create_dir_all(&copy).unwrap();
        for exe in ["PGR CN.exe", "PGR_CN2.exe"] { std::fs::write(copy.join(exe), b"MZ").unwrap(); }
        let save = |game: &str, at: &Path| save_paths(&db, game, &GamePaths { game_dir: Some(at.to_string_lossy().into()), via_xxmi: game == "zzz", ..Default::default() });
        let starts = || match crate::launch::plan(&db, "pgr", false).unwrap() { crate::launch::Plan::Direct { exe, .. } => exe, p => panic!("{p:?}") };
        assert_eq!(save("pgr", &copy).unwrap_err().to_string(), "There's no PGR.exe in that folder. Pick the folder Punishing: Gray Raven is installed in, or the game's exe if it has another name");
        save("pgr", &copy.join("PGR CN.exe")).unwrap();
        assert_eq!(paths(&db, "pgr").unwrap().game_dir.map(PathBuf::from), Some(copy.clone()));
        assert_eq!(starts(), copy.join("PGR CN.exe"));
        save("pgr", &copy.join("PGR_CN2.exe")).unwrap();
        assert_eq!(starts(), copy.join("PGR_CN2.exe"));
        // picked by the exe gachamod knows: that one starts again
        let usual = base.join("PGR");
        std::fs::create_dir_all(&usual).unwrap();
        std::fs::write(usual.join("PGR.exe"), b"MZ").unwrap();
        save("pgr", &usual.join("PGR.exe")).unwrap();
        assert_eq!(starts(), usual.join("PGR.exe"));

        // XXMI Launcher manages this one, and never reads the exe set here
        let xxmi = base.join("XXMI");
        std::fs::create_dir_all(&xxmi).unwrap();
        crate::xxmi_setup::write_config(&xxmi, &[crate::xxmi_setup::Target { code: "ZZMI".into(), game_dir: None }]).unwrap();
        db.set_setting("xxmi.root", &xxmi.to_string_lossy()).unwrap();
        save("zzz", Path::new("")).unwrap();
        let no = "There's no ZenlessZoneZero.exe / ZenlessZoneZeroBeta.exe in that folder. Pick the folder Zenless Zone Zero is installed in";
        assert_eq!(save("zzz", &copy).unwrap_err().to_string(), no);
        assert_eq!(save("zzz", &copy.join("PGR CN.exe")).unwrap_err().to_string(), no);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn xxmis_program_folder_picked_as_a_loader_folder_stands_for_the_games_loader() {
        let db = Db::memory().unwrap();
        let base = temp("xxmi-bin");
        let (xxmi, old) = (base.join("Elsewhere").join("XXMI"), base.join("Old XXMI"));
        let bin = xxmi.join("Resources").join("Bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(bin.join(crate::xxmi::EXE_NAME), b"MZ").unwrap();
        crate::xxmi_setup::write_config(&xxmi, &[crate::xxmi_setup::Target { code: "EFMI".into(), game_dir: None }]).unwrap();
        // the XXMI known so far has its settings and no program
        crate::xxmi_setup::write_config(&old, &[crate::xxmi_setup::Target { code: "EFMI".into(), game_dir: None }]).unwrap();
        db.set_setting("xxmi.root", &old.to_string_lossy()).unwrap();
        let pick = |dir: &Path| save_paths(&db, "ef", &GamePaths { importer_dir: Some(dir.to_string_lossy().into()), ..Default::default() }).unwrap();
        for picked in [&bin, &xxmi, &xxmi.join("EFMI")] {
            pick(picked);
            let p = paths(&db, "ef").unwrap();
            assert_eq!((p.importer_dir.map(PathBuf::from), p.mods_dir.map(PathBuf::from), p.via_xxmi), (Some(xxmi.join("EFMI")), Some(xxmi.join("EFMI").join("Mods")), true), "{}", picked.display());
            assert_eq!(db.setting("xxmi.root").unwrap().map(PathBuf::from), Some(xxmi.clone()));
        }
        // one saved that way by an older version is put right at the next search
        write_paths(&db, "ef", &GamePaths { importer_dir: Some(bin.to_string_lossy().into()), mods_dir: Some(xxmi.join("EFMI").join("Mods").to_string_lossy().into()), ..Default::default() }, true).unwrap();
        apply(&db, &[]).unwrap();
        assert_eq!(paths(&db, "ef").unwrap().importer_dir.map(PathBuf::from), Some(xxmi.join("EFMI")));
        // another folder is taken as it is
        let own = base.join("My EFMI");
        std::fs::create_dir_all(&own).unwrap();
        pick(&own);
        assert_eq!(paths(&db, "ef").unwrap().importer_dir.map(PathBuf::from), Some(own));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn reads_kuro_and_steam_files() {
        assert_eq!(parse_kuro(r#"{"path":"D:\\Wuthering Waves\\Wuthering Waves Game","version":"2.1"}"#), Some(PathBuf::from(r"D:\Wuthering Waves\Wuthering Waves Game")));
        assert_eq!(parse_kuro("{}"), None);
        let vdf = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t\t\"apps\"\n\t\t{\n\t\t\t\"440\"\t\t\"33292355826\"\n\t\t}\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\SteamLibrary\"\n\t}\n}\n";
        assert_eq!(parse_vdf_paths(vdf), vec![PathBuf::from(r"C:\Program Files (x86)\Steam"), PathBuf::from(r"D:\SteamLibrary")]);
        let acf = "\"AppState\"\n{\n\t\"appid\"\t\t\"3513350\"\n\t\"installdir\"\t\t\"Wuthering Waves\"\n}\n";
        assert_eq!(vdf_values(acf, "installdir"), vec!["Wuthering Waves".to_string()]);
    }

    #[test]
    fn finds_an_epic_copy_from_its_manifest() {
        let base = temp("epic");
        let item = format!("\u{feff}{{\"FormatVersion\":0,\"DisplayName\":\"Honkai: Star Rail\",\"InstallLocation\":{},\"LaunchExecutable\":\"launcher_epic.exe\"}}",
            serde_json::to_string(&base.to_string_lossy()).unwrap());
        assert_eq!(parse_epic_manifest(&item), Some(base.clone()));
        assert_eq!(parse_epic_manifest(r#"{"InstallLocation":"  "}"#), None);
        assert_eq!(parse_epic_manifest("not json"), None);
        // Heroic's list: only games, and only names that can go into a link
        let heroic = r#"{"2a4e":{"app_name":"2a4e","install_path":"D:\\Games\\Silver Palace","is_dlc":false},"dlc":{"app_name":"dlc","install_path":"D:\\x","is_dlc":true},"a&b":{"install_path":"D:\\y"},"gone":{"app_name":"gone"}}"#;
        assert_eq!(parse_heroic(heroic), [("2a4e".to_string(), PathBuf::from("D:\\Games\\Silver Palace"))]);
        assert!(parse_heroic("not json").is_empty());
        assert!(holds(&base, &base.join("sub").join("Win64")) && holds(&base, &base) && !holds(&base.join("sub"), &base));
        // HoYoPlay for Epic keeps the game in games\<game folder> under the folder Epic installed
        let game = base.join("games").join("Star Rail Games");
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(game.join("StarRail.exe"), b"").unwrap();
        std::fs::write(base.join("launcher_epic.exe"), b"").unwrap();
        let hsr = def("hsr").unwrap();
        assert_eq!(find_game_dir(hsr, &base), None);
        assert_eq!(find_game_dir_deep(hsr, &base), Some(game));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn reads_folders_from_registry_names() {
        let names = vec![
            r"C:\Program Files\HoYoPlay\games\Genshin Impact game\GenshinImpact.exe.FriendlyAppName".to_string(),
            r"D:\Games\Genshin\GENSHINIMPACT.EXE".to_string(),
            r"C:\Tools\GenshinImpact.exe2.ApplicationCompany".to_string(),
            r"C:\Windows\explorer.exe".to_string(),
        ];
        assert_eq!(folders_from_value_names(&names, "GenshinImpact.exe"),
            vec![PathBuf::from(r"C:\Program Files\HoYoPlay\games\Genshin Impact game"), PathBuf::from(r"D:\Games\Genshin")]);
    }

    #[test]
    fn finds_the_exe_folder_and_keeps_user_folders() {
        let base = temp("detect");
        let zzz = def("zzz").unwrap();
        let game = base.join("ZenlessZoneZero Game");
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(game.join("ZenlessZoneZero.exe"), b"").unwrap();
        assert_eq!(find_game_dir(zzz, &base), Some(game.clone()));
        assert_eq!(find_game_dir(zzz, &game), Some(game.clone()));
        let steam = base.join("steamapps").join("common").join("ZenlessZoneZero");
        let nested = steam.join("Games").join("ZenlessZoneZero Game");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(nested.join("ZenlessZoneZero.exe"), b"").unwrap();
        assert_eq!(find_game_dir(zzz, &steam), None);
        assert_eq!(find_game_dir_deep(zzz, &steam), Some(nested.clone()));
        assert!(in_steam_library(&nested));
        assert!(!in_steam_library(&game));

        let db = Db::memory().unwrap();
        let importer = base.join("ZZMI");
        std::fs::create_dir_all(&importer).unwrap();
        apply(&db, &[Found { game: "zzz", game_dir: Some(game.clone()), importer_dir: Some(importer.clone()), via_xxmi: true }]).unwrap();
        let p = paths(&db, "zzz").unwrap();
        assert!(p.via_xxmi);
        assert_eq!(p.mods_dir.as_deref(), Some(importer.join("Mods").to_string_lossy().as_ref()));

        // the user picks another loader folder; detection leaves it while it exists
        let mine = base.join("My loader");
        std::fs::create_dir_all(&mine).unwrap();
        save_paths(&db, "zzz", &GamePaths { game_dir: p.game_dir.clone(), importer_dir: Some(mine.to_string_lossy().into()), mods_dir: None, via_xxmi: false }).unwrap();
        apply(&db, &[Found { game: "zzz", game_dir: Some(game.clone()), importer_dir: Some(importer.clone()), via_xxmi: true }]).unwrap();
        assert_eq!(paths(&db, "zzz").unwrap().importer_dir.as_deref(), Some(mine.to_string_lossy().as_ref()));

        // once it's gone, detection takes over again
        std::fs::remove_dir_all(&mine).unwrap();
        apply(&db, &[Found { game: "zzz", game_dir: Some(game.clone()), importer_dir: Some(importer.clone()), via_xxmi: true }]).unwrap();
        let p = paths(&db, "zzz").unwrap();
        assert_eq!(p.importer_dir.as_deref(), Some(importer.to_string_lossy().as_ref()));
        assert!(p.via_xxmi);

        let list = list(&db).unwrap();
        let z = list.iter().find(|g| g.id == "zzz").unwrap();
        assert!(z.installed && z.shown && z.mod_count == 0);
        let _ = std::fs::remove_dir_all(&base);
    }
}
