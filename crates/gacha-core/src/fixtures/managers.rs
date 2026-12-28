//! One builder per manager for fixtures.rs: the 24 catalog mods laid out and recorded the way that manager leaves
//! them (docs/managers.md), with its settings, presets and databases under the sandbox's stand-in user folders.
//! Owner: MODTOOLS area. A builder may change a mod in `Ctx::list` to what the manager can hold (No Reload Mod
//! Manager shows one mod per group, ACGCAG only knows GameBanana mods), so tests compare against the list it leaves.

use super::{home, local, paks, roaming, FakeMod, TINY_PNG, VARIANTS};
use crate::error::{Error, Result};
use crate::games::GameDef;
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// What a builder works on.
pub(crate) struct Ctx {
    pub root: PathBuf,
    pub game: &'static GameDef,
    /// The importer's Mods folder, or the game's own for `.pak` mods.
    pub mods: PathBuf,
    /// The folder with d3dx.ini and Mods.
    pub importer: PathBuf,
    pub list: Vec<FakeMod>,
    /// The manager's own files made so far.
    pub files: Vec<PathBuf>,
    /// Mod folders and archives made.
    pub made: usize,
}

pub(crate) struct Builder {
    pub key: &'static str,
    pub name: &'static str,
    pub games: &'static [&'static str],
    pub build: fn(&mut Ctx) -> Result<()>,
}

const XXMI: &[&str] = &["gi", "hsr", "zzz", "ww", "ef"];
const PAKS: &[&str] = &["sp", "nte"];

pub(crate) const ALL: &[Builder] = &[
    Builder { key: "jasm", name: "JASM", games: XXMI, build: jasm },
    Builder { key: "xxmm", name: "XX Mod Manager", games: &["zzz", "gi", "hsr", "ww"], build: xxmm },
    Builder { key: "zzmm", name: "ZZZ ModManager", games: &["zzz"], build: zzmm },
    Builder { key: "peaky", name: "Peaky Mod Manager", games: &["zzz"], build: peaky },
    Builder { key: "wzmm", name: "WZMM", games: &["zzz"], build: wzmm },
    Builder { key: "gmm", name: "GMM", games: &["gi", "zzz"], build: gmm },
    Builder { key: "gimm", name: "GIMM", games: &["gi"], build: gimm },
    Builder { key: "hoyomm", name: "HoyoModManagerGo", games: &["gi", "hsr", "zzz", "ww"], build: hoyomm },
    Builder { key: "ssi", name: "SkinSelectImpact", games: XXMI, build: ssi },
    Builder { key: "emmm", name: "EMMM", games: &["gi", "hsr", "zzz", "ww"], build: emmm },
    Builder { key: "fairy", name: "Fairy's Secret Folder", games: &["zzz"], build: fairy },
    Builder { key: "wuwamoma", name: "WuWa Mod Manager", games: &["ww"], build: wuwamoma },
    Builder { key: "gbmm", name: "GB Mod Manager", games: &["gi", "hsr", "zzz", "ww"], build: gbmm },
    Builder { key: "imm", name: "Integrated Mod Manager", games: XXMI, build: imm },
    Builder { key: "nrmm", name: "No Reload Mod Manager", games: &["gi", "hsr", "zzz", "ef"], build: nrmm },
    Builder { key: "flairx", name: "FlairX Mod Manager", games: &["gi", "hsr", "zzz", "ww", "hi3", "ef"], build: flairx },
    Builder { key: "hestia", name: "Hestia", games: &["ef", "zzz", "ww", "gi", "hsr", "hi3"], build: hestia },
    Builder { key: "d3dxplus", name: "d3dxSkinManage-Plus", games: &["gi", "hsr", "zzz", "ww"], build: d3dxplus },
    Builder { key: "moddeck", name: "ModDeck", games: &["zzz", "hsr", "ww", "ef"], build: moddeck },
    Builder { key: "eous", name: "Eous Modify", games: &["zzz"], build: eous },
    Builder { key: "butler", name: "Mod 管家", games: &["zzz", "hsr", "ww"], build: butler },
    Builder { key: "nahida", name: "Nahida Desktop", games: &["gi", "hsr", "zzz", "ww", "hi3", "ef"], build: nahida },
    Builder { key: "d3dxsm", name: "d3dxSkinManage", games: &["gi", "hsr", "zzz"], build: d3dxsm },
    Builder { key: "acgcag", name: "ACGCAG", games: &["gi"], build: acgcag },
    Builder { key: "modswapper", name: "Simple ModSwapper", games: &["gi", "hsr"], build: modswapper },
    Builder { key: "efmimm", name: "EFMI Mod Manager", games: &["ef"], build: efmimm },
    Builder { key: "modmanager", name: "Modmanager", games: &["gi"], build: modmanager },
    Builder { key: "uyujkk", name: "Integrated Mod Manager (uyujkk)", games: XXMI, build: uyujkk },
    Builder { key: "linked", name: "A manager gachamod doesn't know", games: XXMI, build: linked },
    Builder { key: "loader", name: "A loader without a manager", games: &["gi", "hsr", "zzz", "ww", "hi3", "ef"], build: loader },
    Builder { key: "byhand", name: "The game's folder", games: PAKS, build: paks::by_hand },
    Builder { key: "aurora", name: "Aurora Launcher", games: PAKS, build: paks::aurora },
    Builder { key: "silverium", name: "Silverium", games: &["sp"], build: paks::silverium },
];

// ── helpers ──

impl Ctx {
    /// A mod folder: its ini (or one in each variant's folder), and `preview.png` when the mod has a picture and `pic`
    /// is true.
    fn mod_at(&mut self, dir: &Path, m: &FakeMod, pic: bool) -> Result<()> {
        for v in folders(m) {
            fs::create_dir_all(dir.join(v))?;
            fs::write(dir.join(v).join("mod.ini"), ini(m))?;
        }
        if pic && m.picture { fs::write(dir.join("preview.png"), TINY_PNG)?; }
        self.made += 1;
        Ok(())
    }
    /// A file of the manager's own, written as pretty JSON.
    fn own_json(&mut self, p: &Path, v: &Value) -> Result<()> {
        write_json(p, v)?;
        if !self.files.iter().any(|f| f == p) { self.files.push(p.to_path_buf()); }
        Ok(())
    }
    fn own(&mut self, p: PathBuf) { if !self.files.contains(&p) { self.files.push(p); } }
    fn roaming(&self) -> PathBuf { roaming(&self.root) }
    fn local(&self) -> PathBuf { local(&self.root) }
    fn home(&self) -> PathBuf { home(&self.root) }
    fn mods_str(&self) -> String { self.mods.to_string_lossy().into_owned() }
    /// The mods (index and mod) in catalog order.
    fn each(&self) -> Vec<(usize, FakeMod)> { self.list.iter().cloned().enumerate().collect() }
}

/// The folders in a mod that hold its inis: "" is the mod's own.
fn folders(m: &FakeMod) -> &'static [&'static str] { if m.variants { &VARIANTS } else { &[""] } }

/// The option the game saves for a mod, as d3dx_user.ini names it below the mod's folder.
fn option_of(m: &FakeMod) -> &'static str { if m.variants { "day\\mod.ini\\swapvar" } else { "mod.ini\\swapvar" } }

fn ini(m: &FakeMod) -> String {
    format!("; {} by {}\r\n[Constants]\r\nglobal persist $swapvar = 0\r\n\r\n[KeySwap]\r\nkey = VK_UP\r\ntype = cycle\r\n$swapvar = 0,1\r\n\r\n[TextureOverrideBody]\r\nhash = {}\r\n", m.name, m.author, m.hash)
}

pub(super) fn write_json(p: &Path, v: &Value) -> Result<()> {
    if let Some(d) = p.parent() { fs::create_dir_all(d)?; }
    fs::write(p, serde_json::to_string_pretty(v).map_err(|e| Error::Invalid(e.to_string()))?)?;
    Ok(())
}

/// `name`, or `DISABLED_name` (with `prefix`) when off.
fn named(name: &str, on: bool, prefix: &str) -> String { if on { name.to_string() } else { format!("{prefix}{name}") } }

fn link(target: &Path, at: &Path) -> Result<()> {
    if let Some(p) = at.parent() { fs::create_dir_all(p)?; }
    if crate::migrate::make_link(target, at) { Ok(()) } else { Err(Error::Invalid(format!("Couldn't link {}", at.display()))) }
}

fn sqlite(p: &Path) -> Result<Connection> {
    if let Some(d) = p.parent() { fs::create_dir_all(d)?; }
    Ok(Connection::open(p)?)
}

/// A zip of one mod: its inis, and preview.png at the top when it has a picture.
fn zip_mod(p: &Path, m: &FakeMod) -> Result<()> {
    if let Some(d) = p.parent() { fs::create_dir_all(d)?; }
    let mut z = zip::ZipWriter::new(fs::File::create(p)?);
    let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let io = |e: zip::result::ZipError| Error::Invalid(e.to_string());
    for v in folders(m) {
        z.start_file(if v.is_empty() { "mod.ini".to_string() } else { format!("{v}/mod.ini") }, o).map_err(io)?;
        z.write_all(ini(m).as_bytes())?;
    }
    if m.picture { z.start_file("preview.png", o).map_err(io)?; z.write_all(TINY_PNG)?; }
    z.finish().map_err(io)?;
    Ok(())
}

fn slug(s: &str) -> String { s.to_lowercase().replace(' ', "-") }

/// What the player wrote about a mod.
fn note(m: &FakeMod) -> String { format!("{} by {}", m.tag, m.author) }

// ── JSON-file managers ──

/// JASM: `Mods/Character/<character>/<mod>` with `.JASM_ModConfig.json` and `.JASM_Cover.png`; settings and presets
/// in `%LOCALAPPDATA%\JASM\ApplicationData_<Game>`.
fn jasm(c: &mut Ctx) -> Result<()> {
    let suffix = match c.game.id { "gi" => "Genshin", "hsr" => "Honkai", "ww" => "WuWa", "zzz" => "ZZZ", _ => "Endfield" };
    let app = c.local().join("JASM").join(format!("ApplicationData_{suffix}"));
    let opts = json!({ "ModsFolderPath": c.mods_str(), "UnloadedModsFolderPath": null }).to_string();
    // every value is JSON in a string; characters go by their names without spaces
    let ids: Vec<String> = super::characters(c.game.id).iter().map(|n| n.replace(' ', "")).collect();
    c.own_json(&app.join("LocalSettings.json"), &json!({
        "ModManagerOptions": opts, "AppSettings": json!({ "Language": "en-us" }).to_string(), "AppBackgroundRequestedTheme": "\"Light\"",
        "CharacterOverviewOptions_character": json!({ "PinedCharacters": [ids[0]], "HiddenCharacters": [ids[ids.len() - 1]], "ShowOnlyCharactersWithMods": false, "SortingMethod": "Alphabetical" }).to_string(),
    }))?;
    let mut daily = Vec::new();
    let mut alt = Vec::new();
    for (i, m) in c.each() {
        let dir = c.mods.join("Character").join(m.character.to_lowercase()).join(named(&m.name, m.on, "DISABLED_"));
        c.mod_at(&dir, &m, false)?;
        let id = format!("{:08x}-0000-4000-8000-{:012x}", i + 1, i + 1);
        let prefs = if i % 5 == 1 { json!({ option_of(&m): "1" }) } else { json!({}) };
        write_json(&dir.join(".JASM_ModConfig.json"), &json!({
            "Id": id, "CustomName": m.name, "Author": m.author, "Version": "1.0", "ModUrl": m.url().unwrap_or_default(),
            "ImagePath": if m.picture { ".JASM_Cover.png" } else { "" }, "Description": note(&m), "DateAdded": "13/11/2026 10:00:00",
            "CharacterSkinOverride": "", "Preferences": prefs,
        }))?;
        if m.picture { fs::write(dir.join(".JASM_Cover.png"), TINY_PNG)?; }
        let entry = json!({ "ModId": id, "FullPath": dir.to_string_lossy(), "IsMissing": false, "Preferences": {} });
        if m.on { daily.push(entry); } else if alt.len() < 4 { alt.push(json!({ "ModId": id, "FullPath": dir.to_string_lossy(), "IsMissing": false, "Preferences": { option_of(&m): "1" } })); }
    }
    c.own_json(&app.join("Presets").join("Daily.json"), &json!({ "IsReadOnly": false, "Created": "2026-11-01T10:00:00", "Index": 0, "Mods": daily }))?;
    c.own_json(&app.join("Presets").join("Alt looks.json"), &json!({ "IsReadOnly": false, "Created": "2026-11-02T10:00:00", "Index": 1, "Mods": alt }))?;
    Ok(())
}

/// XX Mod Manager: every mod in its source folder with `mod.json`; the ones on are links in Mods; presets are
/// `<presetPath>\<name>.json` ({name, modIds}).
fn xxmm(c: &mut Ctx) -> Result<()> {
    let lib = c.home().join("Documents").join("XXMM").join("modSource");
    let presets = c.home().join("Documents").join("XXMM").join("presets");
    let mut on = Vec::new();
    for (i, m) in c.each() {
        let dir = lib.join(&m.name);
        c.mod_at(&dir, &m, true)?;
        let id = format!("xx-{i:03}");
        write_json(&dir.join("mod.json"), &json!({
            "author": m.author, "character": m.character, "url": m.url().unwrap_or_else(|| "no url".into()), "tags": [m.tag], "category": "Unknown", "description": note(&m),
            "hotkeys": [{ "key": "K", "description": "" }], "preview": if m.picture { "preview.png" } else { "default.png" }, "id": id, "location": dir.to_string_lossy(), "modName": m.name,
        }))?;
        if m.on { link(&dir, &c.mods.join(&m.name))?; on.push(id); }
    }
    let cfg = c.roaming().join("xx-mod-manager").join("config.json");
    c.own_json(&cfg, &json!({ "modSourcePath": lib.to_string_lossy(), "modTargetPath": c.mods_str(), "presetPath": presets.to_string_lossy(), "language": "en" }))?;
    let off: Vec<String> = (0..c.list.len()).filter(|&i| !c.list[i].on).take(5).map(|i| format!("xx-{i:03}")).collect();
    let preset = |id: &str, name: &str, ids: Vec<String>| json!({ "id": id, "name": name, "location": presets.join(format!("{name}.json")).to_string_lossy(), "modIds": ids, "useExperimentalFeature": false, "experimentalFeatureConfig": {} });
    c.own_json(&presets.join("Default.json"), &preset("p1", "Default", on))?;
    c.own_json(&presets.join("Night out.json"), &preset("p2", "Night out", off))?;
    Ok(())
}

/// ZZZ ModManager: its own folder of mods (`mod.json`), the ones on linked into Mods, presets
/// `<Mods>\..\presets\<name>.json` (arrays of folder names).
fn zzmm(c: &mut Ctx) -> Result<()> {
    let lib = c.home().join("Documents").join("ZZZModManager").join("mods");
    let mut on = Vec::new();
    for (_, m) in c.each() {
        let dir = lib.join(&m.name);
        c.mod_at(&dir, &m, true)?;
        write_json(&dir.join("mod.json"), &json!({ "character": m.character, "description": note(&m), "url": m.url().unwrap_or_default(), "imagePath": if m.picture { "preview.png" } else { "" }, "keyswap": [] }))?;
        if m.on { link(&dir, &c.mods.join(&m.name))?; on.push(m.name.clone()); }
    }
    let presets = c.importer.join("presets");
    c.own_json(&presets.join("Daily.json"), &json!(on))?;
    let swim: Vec<String> = c.list.iter().filter(|m| !m.on).take(4).map(|m| m.name.clone()).collect();
    c.own_json(&presets.join("Beach.json"), &json!(swim))?;
    Ok(())
}

/// Peaky Mod Manager: its library (`modinfo.json`, `cover.png`), the ones on linked into Mods, and the presets backup
/// file it writes in the library.
fn peaky(c: &mut Ctx) -> Result<()> {
    let lib = c.home().join("Documents").join("PeakyLibrary");
    let mut on = Vec::new();
    for (_, m) in c.each() {
        let dir = lib.join(&m.name);
        c.mod_at(&dir, &m, false)?;
        write_json(&dir.join("modinfo.json"), &json!({
            "name": m.name.replace(' ', ""), "title": m.name, "description": note(&m), "source": m.url().unwrap_or_default(),
            "coverImage": if m.picture { "cover.png" } else { "" }, "modType": "Character", "character": m.character.replace(' ', ""), "outfitId": 0,
        }))?;
        if m.picture { fs::write(dir.join("cover.png"), TINY_PNG)?; }
        if m.on { link(&dir, &c.mods.join(&m.name))?; on.push(m.name.clone()); }
    }
    let off: Vec<String> = c.list.iter().filter(|m| !m.on).take(3).map(|m| m.name.clone()).collect();
    c.own_json(&lib.join("Presets_Backup_2026-12-01.json"), &json!({ "Daily": on, "Lazy Sunday": off }))?;
    c.own_json(&c.roaming().join("peakymodmanager-v3").join("config.json"), &json!({ "libraryPath": lib.to_string_lossy(), "targetPath": c.mods_str() }))?;
    Ok(())
}

/// WZMM: on mods in Mods, off mods moved to `<ZZMI>\dismods`, each version it downloaded in `modvars`; what it knows in
/// `%APPDATA%\wzmm\modmeta.json` and `dowlinks.json`, with a copy in each mod, groups in `groups`.
fn wzmm(c: &mut Ctx) -> Result<()> {
    let (dis, vars) = (c.importer.join("dismods"), c.importer.join("modvars"));
    let (mut first, mut known, mut links) = (Vec::new(), serde_json::Map::new(), serde_json::Map::new());
    for (i, m) in c.each() {
        let dir = if m.on { c.mods.join(&m.name) } else { dis.join(&m.name) };
        c.mod_at(&dir, &m, true)?;
        let mut meta = json!({ "name": m.name, "character": m.character, "characterId": 30_000 + i, "category": "Character Skins", "author": m.author, "nsfw": m.adult, "updatedAt": 1_765_000_000_000i64 });
        if let Some(u) = m.url() { meta["id"] = json!(m.gb); meta["sourceUrl"] = json!(u); links.insert(m.name.clone(), json!(u)); }
        // the one in Mods is a copy of the version it names
        if m.gb.is_some() && !m.variants {
            crate::migrate::copy_tree(&dir, &vars.join(&m.name).join("Default"))?;
            fs::write(vars.join(&m.name).join(".active_var"), "Default")?;
        }
        write_json(&dir.join("modmeta.json"), &meta)?;
        known.insert(m.name.to_lowercase(), meta);
        if first.len() < 5 { first.push(m.name.clone()); }
    }
    let w = c.roaming().join("wzmm");
    c.own_json(&w.join("modmeta.json"), &Value::Object(known))?;
    c.own_json(&w.join("dowlinks.json"), &Value::Object(links))?;
    c.own_json(&w.join("settings.json"), &json!({
        "xxmiPath": c.importer.to_string_lossy(), "nsfwMode": "show", "language": "en", "theme": "purple", "favoriteAuthors": [{ "id": 1_234_567, "name": "Petra", "avatar": "icons/cat.jpg" }], "usefulMods": [],
    }))?;
    c.own_json(&w.join("groups").join("group_1.json"), &json!({ "id": "group_1", "name": "Squad", "mods": first, "createdAt": 1, "updatedAt": 2 }))?;
    Ok(())
}

/// SkinSelectImpact: `Mods\SkinSelectImpact\<Character>\<mod>` with `SSI.txt`; the program's `Data\App_Settings.json`
/// and `Data\<prefix>_Presets.json` beside it on the Desktop.
fn ssi(c: &mut Ctx) -> Result<()> {
    let prefix = match c.game.id { "gi" => "GS", "hsr" => "SR", "ww" => "WW", "zzz" => "ZZ", _ => "AE" };
    let data = c.home().join("Desktop").join("SkinSelectImpact").join("Data");
    let mut items = Vec::new();
    for (_, m) in c.each() {
        let dir = c.mods.join("SkinSelectImpact").join(m.character).join(named(&m.name, m.on, "DISABLED "));
        c.mod_at(&dir, &m, true)?;
        fs::write(dir.join("SSI.txt"), format!("Url = {}\r\nNotes = by {}\r\nRandomize = False\r\n", m.url().unwrap_or_default(), m.author))?;
        if m.on { items.push(format!("{}/{}", m.character, m.name)); }
    }
    let mut cfg = serde_json::Map::new();
    for p in ["GS", "SR", "WW", "ZZ", "AE"] { cfg.insert(format!("{p}_Mods_Path"), json!(if p == prefix { c.mods_str() } else { String::new() })); }
    c.own_json(&data.join("App_Settings.json"), &Value::Object(cfg))?;
    c.own_json(&data.join(format!("{prefix}_Presets.json")), &json!([{ "Name": "Main team", "Mods": items, "ModsDisplay": items.join("; ") }]))?;
    Ok(())
}

/// EMMM's per-mod `info.json` and `preview_custom.png` in `Mods\<Character>\<mod>`; collections in its SQLite.
fn emmm(c: &mut Ctx) -> Result<()> {
    let mut on = Vec::new();
    for (_, m) in c.each() {
        let rel = format!("{}/{}", m.character, named(&m.name, m.on, "DISABLED "));
        let dir = c.mods.join(&rel);
        c.mod_at(&dir, &m, false)?;
        write_json(&dir.join("info.json"), &json!({
            "actual_name": m.name, "author": m.author, "version": "1.0", "tags": [m.tag], "description": m.url().unwrap_or_default(),
            "is_favorite": m.on, "is_pinned": false, "is_safe": !m.adult, "preset_name": [], "metadata": {},
        }))?;
        if m.picture { fs::write(dir.join("preview_custom.png"), TINY_PNG)?; }
        if m.on { on.push(rel); }
    }
    let p = c.roaming().join("com.reynalivan.emmm").join("app.db");
    let db = sqlite(&p)?;
    db.execute_batch("CREATE TABLE games (id TEXT PRIMARY KEY, mods_path TEXT); CREATE TABLE collections (id TEXT PRIMARY KEY, game_id TEXT, name TEXT); CREATE TABLE collection_mods (collection_id TEXT, mod_path TEXT);")?;
    db.execute("INSERT INTO games VALUES ('g1', ?1)", [c.mods_str()])?;
    db.execute("INSERT INTO collections VALUES ('c1', 'g1', 'Favourites')", [])?;
    for r in &on { db.execute("INSERT INTO collection_mods VALUES ('c1', ?1)", [r])?; }
    c.own(p);
    Ok(())
}

/// Fairy's Secret Folder: `Mods\Playable Characters\<Character> - Default\<mod>` ("DISABLED " when off) with `.zmm-meta.json` and
/// the folder's `category.json`; its profiles only in the backup file it saves in the Downloads.
fn fairy(c: &mut Ctx) -> Result<()> {
    let tab = c.mods.join("Playable Characters");
    let mut on = Vec::new();
    let mut favs = Vec::new();
    for (_, m) in c.each() {
        let group = format!("{} - Default", m.character);
        let who = m.character.to_lowercase().replace(' ', "_");
        write_json(&tab.join(&group).join("category.json"), &json!({ "character_id": who, "skin_id": format!("{who}_default") }))?;
        let leaf = named(&m.name, m.on, "DISABLED ");
        let dir = tab.join(&group).join(&leaf);
        c.mod_at(&dir, &m, true)?;
        write_json(&dir.join(".zmm-meta.json"), &json!({ "gb_mod_id": m.gb, "downloaded_at": "1765000000", "source_url": m.url(), "gb_last_updated": null, "author": m.author, "original_file_name": null, "notes": note(&m), "tags": [m.tag] }))?;
        if m.on { on.push(format!("{group}/{}", m.name)); }
        if m.picture && favs.len() < 3 { favs.push(m.name.clone()); }
    }
    let profiles = json!([{ "id": "profile_1", "name": "Daily", "createdAt": 1, "updatedAt": 2, "tab": "playable_characters", "enabledModRelativePaths": on }]).to_string();
    c.own_json(&c.home().join("Downloads").join("zzz_mod_hub_backup_2026-12-20.json"), &json!({ "schemaVersion": 1, "exportedAt": "2026-12-20T10:00:00.000Z", "keys": { "mods_path": c.mods_str(), "mod_profiles": profiles, "favoriteMods": json!(favs).to_string() } }))?;
    Ok(())
}

/// WuWa Mod Manager: `Mods\<mod>` (`disabled <mod>` when off) with `mod.json` and `thumbnail.png`; `Mods\presets.json`.
fn wuwamoma(c: &mut Ctx) -> Result<()> {
    let mut on = Vec::new();
    for (i, m) in c.each() {
        let dir = c.mods.join(named(&m.name, m.on, "disabled "));
        c.mod_at(&dir, &m, false)?;
        let id = format!("ww-{i:03}");
        write_json(&dir.join("mod.json"), &json!({ "id": id, "author": m.author, "description": note(&m), "version": "1.0", "category": m.character, "url": m.url().unwrap_or_default() }))?;
        if m.picture { fs::write(dir.join("thumbnail.png"), TINY_PNG)?; }
        if m.on { on.push(id); }
    }
    c.own_json(&c.mods.join("presets.json"), &json!({ "presets": { "u1": { "name": "Daily", "enabled_mods": on } } }))?;
    Ok(())
}

/// GB Mod Manager: mods in Mods (its off switch only flips `enabled`), `%USERPROFILE%\.gb-mod-manager\store.json`.
fn gbmm(c: &mut Ctx) -> Result<()> {
    let mut store = serde_json::Map::new();
    for (_, m) in c.each() {
        let dir = c.mods.join(&m.name);
        c.mod_at(&dir, &m, true)?;
        if let Some(gb) = m.gb {
            store.insert(gb.to_string(), json!({ "id": gb, "name": m.name, "gbId": gb, "fileId": gb + 7, "installPath": dir.to_string_lossy(), "enabled": m.on }));
        }
    }
    // a mod GB Mod Manager doesn't know is on in Mods whatever it had
    for m in c.list.iter_mut() { if m.gb.is_none() { m.on = true; } }
    c.own_json(&c.home().join(".gb-mod-manager").join("store.json"), &json!({ "mods": store, "gamePaths": {} }))?;
    Ok(())
}

/// FlairX Mod Manager: `Mods\<Character>\<mod>` with `mod.json` (author, url, version, isNSFW), and on the Desktop its program, told
/// where XXMI is, with a preset and a favourite.
fn flairx(c: &mut Ctx) -> Result<()> {
    let mut all = serde_json::Map::new();
    for (_, m) in c.each() {
        let dir = c.mods.join(m.character).join(named(&m.name, m.on, "DISABLED_"));
        c.mod_at(&dir, &m, true)?;
        write_json(&dir.join("mod.json"), &json!({
            "author": m.author, "url": m.url().unwrap_or_else(|| "https://".into()), "version": "1.2", "character": "other", "isNSFW": m.adult, "modBroken": false, "statusKeeperSync": true,
            "dateChecked": "2026-08-01T00:00:00.0000000Z", "dateUpdated": "2026-08-01T00:00:00.0000000Z", "hotkeys": [],
        }))?;
        all.insert(m.name.clone(), json!(m.on));
    }
    let short = match c.game.importer { "GIMI" => "GI", "HIMI" => "HI", "SRMI" => "SR", "WWMI" => "WW", "EFMI" => "EF", _ => "ZZ" };
    let own = c.home().join("Desktop").join("FlairX Mod Manager").join("app").join("Settings");
    let root = c.importer.parent().map(|p| p.to_string_lossy().into_owned());
    c.own_json(&own.join("Settings.json"), &json!({ "XXMIRootDirectory": ".\\XXMI", "GameXXMIRootPaths": { c.game.importer: root }, "Theme": "Auto", "SelectedGameIndex": 5, "ShuffleExcludedCategories": {} }))?;
    c.own_json(&own.join("Favorites.json"), &json!({ "FavoriteCategories": {}, "FavoriteMods": { c.game.importer: [c.list[0].name] } }))?;
    c.own_json(&own.join("Presets").join(short).join("Daily.json"), &Value::Object(all))?;
    Ok(())
}

/// Hestia: `⬢HESTIA\metadata.json` in each mod; a mod that's off has its files moved into `DISABLED_BY_HESTIA`, and every
/// second one is put away in `Mods_Archived`. A profile that isn't on, "Travel", is a folder with copies of a few mods.
fn hestia(c: &mut Ctx) -> Result<()> {
    let away = c.importer.join("Mods_Archived");
    let travel = c.importer.join("Mods_Profiles").join("Travel [1fe9ec7a]");
    let mut copied = 0;
    for (i, m) in c.each() {
        let dir = if !m.on && i % 2 == 0 { away.join(&m.name) } else { c.mods.join(&m.name) };
        let files = if m.on || i % 2 == 0 { dir.clone() } else { dir.join("DISABLED_BY_HESTIA") };
        c.mod_at(&files, &m, false)?;
        let meta = dir.join("⬢HESTIA");
        let cover = m.picture.then_some("⬢HESTIA/gb_1_1.png");
        if m.picture { fs::create_dir_all(&meta)?; fs::write(meta.join("gb_1_1.png"), TINY_PNG)?; }
        write_json(&meta.join("metadata.json"), &json!({
            "id": format!("{i:08x}-0000-4000-8000-000000000000"),
            "metadata": { "user": { "title": m.name, "description": null, "hotkeys": [], "notes": format!("by {}", m.author), "folder_path": m.name, "cover_image": cover, "screenshots": [], "category": m.character, "category_id": null }, "prompt_for_missing_metadata": false },
            "source": { "gamebanana": m.gb.map(|g| json!({ "mod_id": g, "url": format!("https://gamebanana.com/mods/{g}") })), "snapshot": { "title": m.name, "authors": [m.author], "version": "1.0" } },
            "unsafe_content": m.adult, "unsafe_content_preference": "Auto", "created_at": "2026-11-13T10:00:00Z", "updated_at": "2026-11-13T10:00:00Z",
        }))?;
        if m.on && copied < 3 { crate::migrate::copy_tree(&dir, &travel.join("Mods").join(&m.name))?; copied += 1; }
    }
    write_json(&travel.join("profile.json"), &json!({ "format_version": 1, "profile_id": "1fe9ec7a", "display_name": "Travel" }))?;
    c.own(travel);
    if away.is_dir() { c.own(away); }
    let game = match c.game.id { "ww" => "wuwa", "ef" => "endfield", "hsr" => "starrail", "gi" => "genshin", "hi3" => "honkai-impact", g => g };
    let toml = c.roaming().join("Hestia").join("hestia.toml");
    fs::create_dir_all(c.roaming().join("Hestia"))?;
    fs::write(&toml, format!("version = 7\nlanguage = \"English\"\ninterface_zoom = 1.1\nmod_install_state = \"Auto\"\nunsafe_content_mode = \"HideShowCounter\"\n\n[profiles_by_game.{game}]\nactive_profile_id = \"7a15244d\"\n\n[[profiles_by_game.{game}.profiles]]\nid = \"7a15244d\"\ndisplay_name = \"Home\"\n\n[[profiles_by_game.{game}.profiles]]\nid = \"1fe9ec7a\"\ndisplay_name = \"Travel\"\n"))?;
    c.own(toml);
    Ok(())
}

/// d3dxSkinManage-Plus: every mod packed in a container of its library with its picture, details in `mod_index.db`; the ones that
/// are on are unpacked in Mods with nothing but their id (`.d3dxmod`).
fn d3dxplus(c: &mut Ctx) -> Result<()> {
    let app = c.local().join("d3dxSkinManage-Plus");
    let store = app.join("data").join(c.game.id);
    c.own_json(&app.join("config").join("games.json"), &json!({ "schema_version": 1, "games": [{ "id": "g1", "name": c.game.name, "name_en": c.game.name, "mods_path": c.mods_str(), "resource_dir": c.game.id }], "last_game_id": "g1", "current_presets": {} }))?;
    let p = app.join("data").join("mod_index.db");
    let db = sqlite(&p)?;
    db.execute_batch("
        CREATE TABLE nodes (id TEXT PRIMARY KEY, name TEXT NOT NULL DEFAULT '', name_en TEXT NOT NULL DEFAULT '', game_id TEXT NOT NULL, parent_id TEXT REFERENCES nodes(id), directory_name TEXT NOT NULL, thumbnail TEXT NOT NULL DEFAULT '', sort_order INTEGER NOT NULL DEFAULT 0, node_type TEXT NOT NULL DEFAULT 'category');
        CREATE TABLE mods (mod_id TEXT PRIMARY KEY, game_id TEXT NOT NULL, node_id TEXT REFERENCES nodes(id), name TEXT NOT NULL DEFAULT '', folder_name TEXT NOT NULL, path TEXT NOT NULL, content_hash TEXT NOT NULL DEFAULT '', info_json TEXT NOT NULL DEFAULT '{}', preview_images_json TEXT NOT NULL DEFAULT '[]', imported_at TEXT NOT NULL);
        CREATE TABLE deployment_records (mod_id TEXT PRIMARY KEY REFERENCES mods(mod_id), state TEXT NOT NULL, actual_path TEXT NOT NULL DEFAULT '');")?;
    for ch in super::characters(c.game.id) { db.execute("INSERT INTO nodes (id, name_en, game_id, directory_name, node_type) VALUES (?1, ?2, 'g1', ?1, 'character')", params![slug(ch), ch])?; }
    let mut on = serde_json::Map::new();
    for (i, m) in c.each() {
        let id = format!("{:08x}000040008000{:012x}", i + 1, i + 1);
        let body = format!("{}.zip", m.name);
        let container = store.join("mods").join(slug(m.character)).join(&m.name);
        write_json(&container.join(".d3dxmod"), &json!({ "schema": 1, "kind": "d3dxSkinManage-Plus.mod-container", "body": body, "body_type": "archive", "content_hash": "", "mod_id": id, "imported_at": "2026-11-01T10:00:00" }))?;
        zip_mod(&container.join(&body), &FakeMod { picture: false, ..m.clone() })?;
        if m.picture { let at = container.join(".d3dxmeta").join("previews"); fs::create_dir_all(&at)?; fs::write(at.join("main.png"), TINY_PNG)?; }
        let info = json!({ "author": m.author, "description": note(&m), "version": "1.0", "url": m.url().unwrap_or_default(), "age_rating": if m.adult { "R" } else { "G" }, "tags": [m.tag],
            "custom_data": { "gamebanana": m.gb.map(|g| json!({ "mod_id": g, "page_url": format!("https://gamebanana.com/mods/{g}"), "submitter_name": m.author })) } });
        let pictures = if m.picture { json!([{ "scope": "container", "path": ".d3dxmeta/previews/main.png" }]) } else { json!([]) };
        db.execute("INSERT INTO mods VALUES (?1, 'g1', ?2, ?3, ?3, ?4, '', ?5, ?6, '2026-11-01T10:00:00')", params![id, slug(m.character), m.name, body, info.to_string(), pictures.to_string()])?;
        db.execute("INSERT INTO deployment_records VALUES (?1, ?2, '')", params![id, if m.on { "active" } else { "absent" }])?;
        if m.on {
            let dir = c.mods.join(&m.name);
            c.mod_at(&dir, &m, false)?;
            write_json(&dir.join(".d3dxmod"), &json!({ "kind": "d3dxSkinManage-Plus.deployment", "mod_id": id, "content_hash": "" }))?;
            on.entry(slug(m.character)).or_insert_with(|| json!([])).as_array_mut().into_iter().for_each(|a| a.push(json!(id)));
        } else {
            c.made += 1;
        }
    }
    c.own(p);
    c.own_json(&app.join("data").join("presets.json"), &json!({ "version": 2, "presets": [{ "id": "p1", "name": "Daily", "description": "", "game_id": "g1", "is_default": false, "character_mods": on, "mod_variants": {} }] }))?;
    Ok(())
}

/// ModDeck: `Mods\<Character>\<mod>` (`DISABLED_` when off), `%APPDATA%\ModDeck\settings.json`, roster schemes and
/// per-mod variant presets.
fn moddeck(c: &mut Ctx) -> Result<()> {
    let gid = match c.game.id { "hsr" => "honkai-star-rail", "ww" => "wuthering-waves", "ef" => "endfield", g => g };
    let base = c.roaming().join("ModDeck");
    let presets = base.join("presets").join(gid);
    let mut daily = serde_json::Map::new();
    let mut alt = serde_json::Map::new();
    for (_, m) in c.each() {
        let dir = c.mods.join(m.character).join(named(&m.name, m.on, "DISABLED_"));
        c.mod_at(&dir, &m, true)?;
        if m.on {
            let e = daily.entry(m.character.to_string()).or_insert_with(|| json!({ "mods": [] }));
            e["mods"].as_array_mut().into_iter().for_each(|a| a.push(json!({ "modName": m.name })));
        } else if alt.len() < 2 && !alt.contains_key(m.character) {
            let file = presets.join(m.character).join(format!("{}.json", m.name));
            let key = format!("$\\mods\\{}\\{}\\{}", m.character, m.name, option_of(&m));
            c.own_json(&file, &json!([{ "id": "v1", "name": "Alt", "modName": m.name, "characterFolder": m.character, "activeIniFiles": ["mod.ini"], "variables": { key: "1" }, "updatedAt": 1 }]))?;
            alt.insert(m.character.to_string(), json!({ "mods": [{ "modName": m.name, "presetId": "v1" }] }));
        }
    }
    c.own_json(&base.join("settings.json"), &json!({ "schemaVersion": 3, "activeGameId": gid, "games": { gid: { "modsPath": c.mods_str(), "launchArgs": "-popupwindow" } }, "ui": { "language": "auto" } }))?;
    let last = super::characters(c.game.id).last().copied().unwrap_or_default();
    c.own_json(&base.join("characters.json"), &json!({ "schemaVersion": 1, "games": { gid: { last: { "hidden": true, "canonicalEnName": last } } } }))?;
    c.own_json(&presets.join("roster-presets.json"), &json!({ "schemaVersion": 1, "gameId": gid, "presets": [
        { "id": "r1", "name": "Daily", "gameId": gid, "updatedAt": 1, "assignments": daily },
        { "id": "r2", "name": "Alt looks", "gameId": gid, "updatedAt": 2, "assignments": alt },
    ] }))?;
    Ok(())
}

/// Mod 管家: `Mods\<Character>\<mod>` and a repository folder beside Mods for mods it keeps out; `%USERPROFILE%\
/// .mod-manager\config.json` and `presets.json`.
fn butler(c: &mut Ctx) -> Result<()> {
    let key = c.game.importer.to_lowercase();
    let repo = c.importer.join("Mod Repository");
    let xxmi = c.importer.parent().map(Path::to_path_buf).unwrap_or_default();
    let mut on = Vec::new();
    let mut pinned = Vec::new();
    for (i, m) in c.each() {
        // half the mods that are off sit in the repository, the rest are DISABLED_ in Mods
        let dir = if !m.on && i % 2 == 0 { repo.join(m.character).join(&m.name) } else { c.mods.join(m.character).join(named(&m.name, m.on, "DISABLED_")) };
        c.mod_at(&dir, &m, true)?;
        let id = format!("{}/{}", m.character, m.name);
        if m.on { on.push(id.clone()); }
        if m.picture && pinned.len() < 2 { pinned.push(id); }
    }
    let game = json!({ "xxmi_root": xxmi.to_string_lossy(), "importer": c.game.importer, "mods_dir": c.mods_str(),
        "libraries": [format!("{}/Mod Repository", c.game.importer)], "libs_abs": [], "char_overrides": {}, "pinned_mods": pinned });
    let dir = c.home().join(".mod-manager");
    c.own_json(&dir.join("config.json"), &json!({ "schema": 2, "active_game": key, "games": { key.clone(): game }, "lang": "zh" }))?;
    c.own_json(&dir.join("presets.json"), &json!({ key: { "Daily": { "enabled": on, "total": c.list.len(), "saved": 1_765_000_000 } } }))?;
    Ok(())
}

/// ACGCAG (Genshin): its folder on the Downloads, `acgcag_mods\<id>\<id>.json` with the archive and picture, and its
/// own GIMI where the installed ones are `3dmigoto\Mods\<id>`. It only holds GameBanana mods.
fn acgcag(c: &mut Ctx) -> Result<()> {
    let home = c.home().join("Downloads").join("acgcag");
    for (i, m) in c.list.iter_mut().enumerate() { if m.gb.is_none() { m.gb = Some(700_000 + i as u64); } }
    for (_, m) in c.each() {
        let id = m.gb.unwrap_or_default().to_string();
        let d = home.join("acgcag_mods").join(&id);
        let file = format!("{}.zip", slug(&m.name));
        zip_mod(&d.join(&file), &m)?;
        let picture = format!("{id}.png");
        if m.picture { fs::write(d.join(&picture), TINY_PNG)?; }
        write_json(&d.join(format!("{id}.json")), &json!({
            "itemid": id, "mod_name": m.name, "nsfw": m.adult, "character": m.character, "preview_image_url": "",
            "local_preview_file": picture, "file_name": file, "download_count": 5, "download_url": "",
        }))?;
        if m.on { c.mod_at(&home.join("3dmigoto").join("Mods").join(&id), &m, false)?; } else { c.made += 1; }
    }
    c.own_json(&home.join("config").join("acgcag_config.json"), &json!({ "has_run_setup": true }))?;
    Ok(())
}

/// On mods in Mods, off mods moved to `folder` beside it.
fn parked(c: &mut Ctx, folder: &str) -> Result<()> {
    let off = c.importer.join(folder);
    for (_, m) in c.each() {
        let dir = if m.on { c.mods.join(&m.name) } else { off.join(&m.name) };
        c.mod_at(&dir, &m, true)?;
    }
    Ok(())
}

/// Simple ModSwapper: `disabledMods`, and in the loader's folder, where its program is, its presets and marks.
fn modswapper(c: &mut Ctx) -> Result<()> {
    parked(c, "disabledMods")?;
    let names = |on: bool| -> Vec<String> { c.list.iter().filter(|m| m.on == on).map(|m| m.name.clone()).collect() };
    let (on, off, marks) = (names(true), names(false), json!({ c.list[0].name.clone(): { "favorite": true, "nsfw": false } }));
    c.own_json(&c.importer.join("mod_presets.json"), &json!({ c.mods_str().replace('\\', "/"): { "Daily": { "enabled": on, "disabled": off } } }))?;
    c.own_json(&c.importer.join("modswapper.json"), &marks)
}

/// EFMI Mod Manager: `Disabled_Mods`, folders with names of their own, and on the Desktop its program with the names, pictures and
/// groups. What it installed from GameBanana says so in the mod's folder.
fn efmimm(c: &mut Ctx) -> Result<()> {
    let off = c.importer.join("Disabled_Mods");
    let (mut names, mut images, mut groups) = (serde_json::Map::new(), serde_json::Map::new(), serde_json::Map::new());
    for (i, m) in c.each() {
        let folder = format!("{} {:02}", m.character, i + 1);
        let dir = if m.on { c.mods.join(&folder) } else { off.join(&folder) };
        c.mod_at(&dir, &m, false)?;
        names.insert(folder.clone(), json!(m.name));
        let own = dir.join(".efmi_mod_manager");
        if m.gb.is_some() { write_json(&own.join("source.json"), &json!({ "instance_id": format!("i{i}"), "provider": "gamebanana", "submission_id": m.gb, "file_id": i, "folder_name": folder, "path": dir.to_string_lossy(), "source_url": m.url(), "installed_at": 1 }))?; }
        if m.picture { fs::create_dir_all(&own)?; fs::write(own.join("cover.png"), TINY_PNG)?; images.insert(folder.clone(), json!(".efmi_mod_manager\\cover.png")); }
        groups.entry(m.character).or_insert_with(|| json!([])).as_array_mut().into_iter().for_each(|a| a.push(json!(folder)));
    }
    let app = c.home().join("Desktop").join("EFMI_Mod_Manager_v2.0");
    c.own_json(&app.join("mod_manager_config.json"), &json!({ "schema_version": 1, "language": "auto", "game_path": c.importer.to_string_lossy(), "mod_notes": names, "mod_images": images, "mod_groups": groups, "group_order": [], "collapsed_groups": [] }))
}

/// Modmanager: `Mods Disabled` has every mod, Mods a copy of each that is on.
fn modmanager(c: &mut Ctx) -> Result<()> {
    let all = c.importer.join("Mods Disabled");
    for (_, m) in c.each() {
        c.mod_at(&all.join(&m.name), &m, true)?;
        if m.on { crate::migrate::copy_tree(&all.join(&m.name), &c.mods.join(&m.name))?; }
    }
    Ok(())
}

/// No manager: the importer unpacked on the desktop with its mods in it (`DISABLED ` when off), the values the game saved for
/// the ones that are on, and the shared files every old copy has.
fn loader(c: &mut Ctx) -> Result<()> {
    let at = c.home().join("Desktop").join(c.game.importer);
    let mut saved = "[Constants]\r\n".to_string();
    for (_, m) in c.each() {
        c.mod_at(&at.join("Mods").join(named(&m.name, m.on, "DISABLED ")), &m, true)?;
        if m.on { saved += &format!("$\\mods\\{}\\{} = 1\r\n", m.name.to_lowercase(), option_of(&m)); }
    }
    fs::create_dir_all(at.join("Mods").join("BufferValues"))?;
    fs::write(at.join("Mods").join("BufferValues").join("HealthBar.ini"), "[Constants]\r\nglobal $x = 1\r\n")?;
    fs::write(at.join("d3dx_user.ini"), saved)?;
    fs::write(at.join("3DMigoto Loader.exe"), b"")?;
    fs::write(at.join("d3dx.ini"), format!("[Loader]\r\ntarget = {}\r\n\r\n[Include]\r\ninclude_recursive = Mods\r\n", c.game.process_names.first().copied().unwrap_or_default()))?;
    c.own(at);
    Ok(())
}

/// A manager nobody wrote a reader for: every mod in its own folder, the ones on linked into Mods.
fn linked(c: &mut Ctx) -> Result<()> {
    let lib = c.home().join("Documents").join("Some manager").join(c.game.importer).join("Mods");
    for (_, m) in c.each() {
        let dir = lib.join(m.character).join(&m.name);
        c.mod_at(&dir, &m, true)?;
        if m.on { link(&dir, &c.mods.join(&m.name))?; }
    }
    Ok(())
}

/// uyujkk's Integrated Mod Manager: every mod in its repository, the ones on in Mods as links or copies, and beside its program in
/// Programs `WinUI3\beta-shell.json` (repositories, copies, tags, combinations) and `config.ini` (pages).
fn uyujkk(c: &mut Ctx) -> Result<()> {
    use base64::Engine;
    let b64 = |parts: &[&str]| parts.iter().map(|p| base64::engine::general_purpose::STANDARD.encode(p)).collect::<Vec<_>>().join("\t");
    let lib = c.home().join("Documents").join("Mod repository").join(c.game.importer);
    let from = lib.to_string_lossy().into_owned();
    let mut ini = format!("source_dir={}\r\ntarget_dir={}\r\nlauncher_path=\r\ntheme={}\r\nlanguage={}\r\n", b64(&[&from]), b64(&[&c.mods_str()]), b64(&["dark"]), b64(&["en"]));
    let (mut on, mut copies, mut tags) = (Vec::new(), Vec::new(), serde_json::Map::new());
    for (i, m) in c.each() {
        let (dir, rel) = (lib.join(m.character).join(&m.name), format!("{}\\{}", m.character, m.name));
        c.mod_at(&dir, &m, true)?;
        if let Some(u) = m.url() { ini += &format!("mod_link={}\r\n", b64(&[&dir.to_string_lossy(), &u])); }
        tags.insert(rel.replace('\\', "/"), json!([m.tag]));
        if !m.on { continue; }
        let at = c.mods.join(&m.name);
        if i % 2 == 0 { link(&dir, &at)?; } else {
            crate::migrate::copy_tree(&dir, &at)?;
            copies.push(json!({ "RepositoryId": "r1", "SourceRelativePath": rel, "DeployedPath": at.to_string_lossy(), "RecordedAtUtc": "2026-12-01T00:00:00+00:00", "Origin": "copied" }));
        }
        on.push(rel);
    }
    let home = c.local().join("Programs").join("Integrated Mod Manager").join("WinUI3");
    let key = json!(["r1", from.to_uppercase()]).to_string();
    c.own_json(&home.join("beta-shell.json"), &json!({
        "ThemePreference": "system", "SelectedRepositoryId": "r1", "Repositories": [{ "Id": "r1", "Name": c.game.short, "SourcePath": from, "TargetPath": c.mods_str(), "UseDirectoryLinks": true, "CharacterAvatarBindings": {} }],
        "CopyDeployments": copies, "LocalLibraries": { key: { "ModTags": tags, "ModPreviewFiles": {}, "Filters": [] } }, "ModPersistentSlots": [], "CharacterOutfits": [],
        "ConfigurationProfiles": [{ "Id": "p1", "RepositoryId": "r1", "Name": "Daily", "Character": null, "ModRelativePaths": on, "IncludesPersistentState": false, "PersistentStates": [], "UpdatedAtUtc": "2026-12-01T00:00:00+00:00" }],
    }))?;
    fs::write(home.join("config.ini"), ini)?;
    c.own(home.join("config.ini"));
    Ok(())
}

// ── managers with a database, archives or a layout of their own ──

/// GMM: mods in `Mods\<character>\<mod>` (`DISABLED_` when off), details and presets in `%APPDATA%\GenshinModManager\
/// app_data.sqlite` (`app_data_zzz.sqlite` for ZZZ).
fn gmm(c: &mut Ctx) -> Result<()> {
    let p = c.roaming().join("GenshinModManager").join(if c.game.id == "gi" { "app_data.sqlite".to_string() } else { format!("app_data_{}.sqlite", c.game.id) });
    let db = sqlite(&p)?;
    db.execute_batch("
        CREATE TABLE settings (key TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL);
        CREATE TABLE assets (id INTEGER PRIMARY KEY AUTOINCREMENT, entity_id INTEGER NOT NULL, name TEXT NOT NULL, description TEXT, folder_name TEXT NOT NULL UNIQUE, image_filename TEXT, author TEXT, category_tag TEXT);
        CREATE TABLE presets (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT UNIQUE NOT NULL, is_favorite INTEGER NOT NULL DEFAULT 0);
        CREATE TABLE preset_assets (preset_id INTEGER NOT NULL, asset_id INTEGER NOT NULL, is_enabled INTEGER NOT NULL, PRIMARY KEY (preset_id, asset_id));")?;
    db.execute("INSERT INTO settings VALUES ('mods_folder_path', ?1)", [c.mods_str()])?;
    db.execute("INSERT INTO presets (name) VALUES ('Daily'), ('Party')", [])?;
    for (i, m) in c.each() {
        let ch = slug(m.character);
        c.mod_at(&c.mods.join(&ch).join(named(&m.name, m.on, "DISABLED_")), &m, true)?;
        db.execute("INSERT INTO assets (entity_id, name, description, folder_name, image_filename, author, category_tag) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![i as i64 % 6 + 1, m.name, m.url().unwrap_or_default(), format!("{ch}/{}", m.name), if m.picture { "preview.png" } else { "" }, m.author, m.tag])?;
        let id = db.last_insert_rowid();
        db.execute("INSERT INTO preset_assets VALUES (1, ?1, ?2)", params![id, m.on as i64])?;
        if i % 3 == 0 { db.execute("INSERT INTO preset_assets VALUES (2, ?1, 1)", [id])?; }
    }
    c.own(p);
    Ok(())
}

/// GIMM: its collection folder (`GIMM.jsonc` per mod); a mod is on when a copy is in Mods.
fn gimm(c: &mut Ctx) -> Result<()> {
    let lib = c.home().join("Documents").join("GIMM Mods");
    for (_, m) in c.each() {
        let dir = lib.join(&m.name);
        c.mod_at(&dir, &m, true)?;
        write_json(&dir.join("GIMM.jsonc"), &json!({ "character": m.character, "name": m.name, "author": m.author, "version": "1.0", "locked": false }))?;
        if m.on { crate::migrate::copy_tree(&dir, &c.mods.join(&m.name))?; }
    }
    c.own_json(&c.roaming().join("gimm").join("config.json"), &json!({ "modFolder": lib.to_string_lossy(), "gimiFolder": c.mods_str() }))?;
    Ok(())
}

/// A rosedb data file (HoyoModManagerGo's settings): each key with its new text, or None where it was deleted, in the order they
/// were written.
pub(crate) fn rosedb(kept: &[(&str, Option<&str>)]) -> Vec<u8> {
    fn varint(out: &mut Vec<u8>, mut n: u64) { while n >= 0x80 { out.push(n as u8 | 0x80); n >>= 7; } out.push(n as u8); }
    fn chunk(out: &mut Vec<u8>, data: &[u8], kind: u8) {
        let mut head = (data.len() as u16).to_le_bytes().to_vec();
        head.push(kind);
        let mut sum = crc32fast::Hasher::new();
        sum.update(&head);
        sum.update(data);
        out.extend_from_slice(&sum.finalize().to_le_bytes());
        out.extend_from_slice(&head);
        out.extend_from_slice(data);
    }
    const BLOCK: usize = 32 * 1024;
    let mut out: Vec<u8> = Vec::new();
    for (i, (k, v)) in kept.iter().enumerate() {
        let batch = 1_990_000_000_000_000_000 + i as u64;
        let id = batch.to_string();
        // each is followed by a record that its batch is done
        for (kind, key, value) in [(u8::from(v.is_none()), *k, v.unwrap_or_default()), (2, id.as_str(), "")] {
            let mut r = vec![kind];
            varint(&mut r, batch);
            // the lengths are signed there: twice the number
            varint(&mut r, key.len() as u64 * 2);
            varint(&mut r, value.len() as u64 * 2);
            varint(&mut r, 0);
            r.extend_from_slice(key.as_bytes());
            r.extend_from_slice(value.as_bytes());
            // no room for a head and something: the block is filled up
            if BLOCK - out.len() % BLOCK <= 7 { out.resize(out.len().next_multiple_of(BLOCK), 0); }
            if r.len() + 7 <= BLOCK - out.len() % BLOCK { chunk(&mut out, &r, 0); continue; }
            let mut at = 0;
            while at < r.len() {
                let n = (BLOCK - out.len() % BLOCK - 7).min(r.len() - at);
                chunk(&mut out, &r[at..at + n], if at == 0 { 1 } else if at + n == r.len() { 3 } else { 2 });
                at += n;
            }
        }
    }
    out
}

/// HoyoModManagerGo: its store `<root>\<Game>\<character>\<mod>` with the mod packed in it, copies of the ones on in Mods as
/// `<id>_<mod>`, `%LOCALAPPDATA%\HoyoModManagerGo\cache\hmm.db` and the store root in its rosedb files.
fn hoyomm(c: &mut Ctx) -> Result<()> {
    let (folder, game) = match c.game.id { "gi" => ("Genshin", 1), "hsr" => ("StarRail", 2), "zzz" => ("ZZZ", 3), _ => ("WuWa", 4) };
    let store = c.home().join("HoyoModManager");
    let cache = c.local().join("HoyoModManagerGo").join("cache");
    fs::create_dir_all(cache.join("rosedb_basic"))?;
    let segf = cache.join("rosedb_basic").join("000000001.SEG");
    fs::write(&segf, rosedb(&[("darktheme", Some("dark")), ("root_mod_dir", Some(&store.to_string_lossy())), ("startscreen", Some("genshin"))]))?;
    c.own(segf);
    let p = cache.join("hmm.db");
    let db = sqlite(&p)?;
    db.execute_batch("
        CREATE TABLE mod (id INTEGER PRIMARY KEY, fname TEXT, game INTEGER, char_name TEXT, char_id INTEGER, selected BOOLEAN, preview_images TEXT, gb_id INTEGER, mod_link TEXT, gb_file_name TEXT, gb_download_link TEXT);
        CREATE TABLE playlist (id INTEGER PRIMARY KEY, playlist_name TEXT, game INTEGER);
        CREATE TABLE playlist_mod_cross_ref (playlist_id INTEGER, mod_id INTEGER, PRIMARY KEY (playlist_id, mod_id));
        CREATE TABLE tag (mod_id INTEGER NOT NULL, tag_name TEXT NOT NULL DEFAULT '', PRIMARY KEY (mod_id, tag_name));")?;
    db.execute("INSERT INTO playlist VALUES (1, 'Daily', ?1), (2, 'Spare', ?1)", [game])?;
    for (i, m) in c.each() {
        let id = i as i64 + 1;
        let dir = store.join(folder).join(m.character).join(&m.name);
        // it saves space: the mod is a zip in its folder
        zip_mod(&dir.join(format!("{}.zip", m.name)), &m)?;
        if m.on { c.mod_at(&c.mods.join(format!("{id}_{}", m.name)), &m, true)?; } else { c.made += 1; }
        db.execute("INSERT INTO mod (id, fname, game, char_name, char_id, selected, gb_id, mod_link) VALUES (?1, ?2, ?3, ?4, 1, ?5, ?6, ?7)",
            params![id, m.name, game, m.character, m.on, m.gb.map(|g| g as i64), m.url()])?;
        db.execute("INSERT INTO tag VALUES (?1, ?2)", params![id, m.tag])?;
        db.execute("INSERT INTO playlist_mod_cross_ref VALUES (?1, ?2)", params![if m.on { 1 } else { 2 }, id])?;
    }
    c.own(p);
    Ok(())
}

/// Integrated Mod Manager: every mod in its store inside Mods, links to the ones on in its links folder, and
/// `%LOCALAPPDATA%\Integrated Mod Manager (IMM)\config<CODE>.json` with each mod's details and the presets.
fn imm(c: &mut Ctx) -> Result<()> {
    let code = match c.game.id { "gi" => "GI", "hsr" => "SR", "zzz" => "ZZ", "ww" => "WW", _ => "EF" };
    let store = c.mods.join(crate::imm::STORE);
    let links = c.mods.join(crate::imm::LINKS);
    let mut data = serde_json::Map::new();
    let mut on = Vec::new();
    for (i, m) in c.each() {
        let key = format!("{}\\{}", m.character, m.name);
        let dir = store.join(m.character).join(&m.name);
        c.mod_at(&dir, &m, true)?;
        if m.on { link(&dir, &links.join(m.character).join(&m.name))?; on.push(key.clone()); }
        data.insert(key, json!({ "source": m.url().unwrap_or_default(), "tags": [m.tag], "note": format!("by {}", m.author), "installedAt": 1_765_000_000_000i64 + i as i64 }));
    }
    let off: Vec<String> = c.list.iter().filter(|m| !m.on).take(4).map(|m| format!("{}\\{}", m.character, m.name)).collect();
    let dir = c.local().join("Integrated Mod Manager (IMM)");
    c.own_json(&dir.join("config.json"), &json!({
        "version": "4.0.0", "lang": "en", "game": code, "XXMI": c.importer.parent().map(|p| p.to_string_lossy().into_owned()), "online": { "filter": "Mod", "modView": 0, "nsfw": 0 },
    }))?;
    c.own_json(&dir.join(format!("config{code}.json")), &json!({ "settings": { "launch": 0, "hotReload": 1, "customCategories": {} }, "data": data, "presets": [
        { "name": "Daily", "data": on, "hotkey": "alt+control+digit1" },
        { "name": "Swap day", "data": off, "hotkey": "" },
    ] }))?;
    Ok(())
}

/// No Reload Mod Manager: `Mods\_MANAGED_\group_<n>\<mod>` per character, each ini gated with NRMM's copy beside it,
/// `modname`, `modlink`, `icon.png`; the slot that shows in d3dx_user.ini. One mod per group shows, so only the
/// first of each character that's on stays on.
fn nrmm(c: &mut Ctx) -> Result<()> {
    let managed = c.mods.join(crate::nrmm::MANAGED);
    fs::create_dir_all(&managed)?;
    fs::write(managed.join("manager_group.ini"), "namespace = modmanageragl\\group_manager\n")?;
    fs::write(managed.join("nrmm_include.ini"), "[IncludeKeypress]\ninclude = nrmm_keypress.txt")?;
    let chars: Vec<&'static str> = {
        let mut v: Vec<&'static str> = Vec::new();
        for m in &c.list { if !v.contains(&m.character) { v.push(m.character); } }
        v
    };
    let mut user = String::from("[Constants]\r\n");
    for (gi, ch) in chars.iter().enumerate() {
        let group = gi as u32 + 1;
        let gdir = managed.join(format!("group_{group}"));
        fs::create_dir_all(&gdir)?;
        fs::write(gdir.join(format!("group_{group}.ini")), format!("namespace = modmanageragl\\group_{group}\n[Constants]\npersist global $active_slot = 0\n"))?;
        fs::write(gdir.join("groupname"), ch)?;
        let mut active = 0;
        let mut slot = 0;
        for i in 0..c.list.len() {
            if c.list[i].character != *ch { continue; }
            slot += 1;
            if c.list[i].on && active == 0 { active = slot; } else { c.list[i].on = false; }
            let m = c.list[i].clone();
            let dir = gdir.join(&m.name);
            let gate = format!("$managed_slot_id == $\\modmanageragl\\group_{group}\\active_slot");
            for v in folders(&m) {
                let (at, space) = (dir.join(v), slug(&format!("{}{v}", m.name)));
                fs::create_dir_all(&at)?;
                fs::write(at.join("mod.ini_managed_backup"), format!("namespace = {space}\r\n{}", ini(&m)))?;
                fs::write(at.join("mod.ini"), format!(
                    "namespace = {space}\n[Constants]\nglobal $managed_slot_id = {slot}\nglobal persist $swapvar = 0\n\n[KeySwap]\ncondition = {gate}\nkey = VK_UP\ntype = cycle\n$swapvar = 0,1\n\n[TextureOverrideBody]\nhash = {}\nmatch_priority = 0\nif {gate}\nendif\n", m.hash))?;
            }
            fs::write(dir.join("modname"), &m.name)?;
            if let Some(u) = m.url() { fs::write(dir.join("modlink"), u)?; }
            if m.picture { fs::write(dir.join("icon.png"), TINY_PNG)?; }
            c.made += 1;
        }
        user.push_str(&format!("$\\modmanageragl\\group_{group}\\active_slot = {active}\r\n"));
    }
    let ufile = c.importer.join("d3dx_user.ini");
    fs::write(&ufile, user)?;
    c.own(ufile);
    c.own_json(&c.roaming().join("com.aglg").join("No Reload Mod Manager").join("shared_preferences.json"), &json!({ "flutter.mods_path": c.mods_str() }))?;
    Ok(())
}

/// Eous Modify (ZZZ): mods in Mods (`DISABLED_` when off), what it knows in `%APPDATA%\com.eousmodify.modmanager\
/// eous-modify.db`.
fn eous(c: &mut Ctx) -> Result<()> {
    let p = c.roaming().join("com.eousmodify.modmanager").join("eous-modify.db");
    let db = sqlite(&p)?;
    db.execute_batch("
        CREATE TABLE categories (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT UNIQUE NOT NULL, slug TEXT UNIQUE NOT NULL);
        CREATE TABLE agents (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, full_name TEXT, slug TEXT UNIQUE NOT NULL, details TEXT, base_image TEXT, custom_image TEXT, is_builtin INTEGER NOT NULL DEFAULT 0);
        CREATE TABLE mods (id INTEGER PRIMARY KEY AUTOINCREMENT, agent_id INTEGER, category_id INTEGER, category_item_id INTEGER, name TEXT NOT NULL, folder_name TEXT NOT NULL UNIQUE, image_filename TEXT, author TEXT);
        CREATE TABLE mod_groups (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, base_image TEXT);
        CREATE TABLE mod_group_members (group_id INTEGER NOT NULL, mod_id INTEGER NOT NULL UNIQUE, PRIMARY KEY (group_id, mod_id));
        CREATE TABLE settings (key TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL);
        INSERT INTO mod_groups (name) VALUES ('Beach set');")?;
    db.execute("INSERT INTO settings VALUES ('mods_folder_path', ?1)", [c.mods_str()])?;
    for ch in super::characters(c.game.id) {
        let short = ch.split(' ').next().unwrap_or(ch);
        db.execute("INSERT INTO agents (name, full_name, slug, is_builtin) VALUES (?1, ?2, ?3, 1)", params![short, ch, slug(ch)])?;
    }
    for (i, m) in c.each() {
        // Eous names folders freely: these don't say the character, only its database does
        let folder = format!("Mod {:02}", i + 1);
        c.mod_at(&c.mods.join(named(&folder, m.on, "DISABLED_")), &m, true)?;
        let agent: i64 = db.query_row("SELECT id FROM agents WHERE full_name = ?1", [m.character], |r| r.get(0))?;
        db.execute("INSERT INTO mods (agent_id, name, folder_name, image_filename, author) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![agent, m.name, folder, if m.picture { "preview.png" } else { "" }, m.author])?;
        if i % 6 == 1 { db.execute("INSERT INTO mod_group_members VALUES (1, ?1)", [db.last_insert_rowid()])?; }
    }
    c.own(p);
    Ok(())
}

/// Nahida Desktop: mods in Mods (`DISABLED ` when off), presets in `%USERPROFILE%\.nahida-desktop\data.db`.
fn nahida(c: &mut Ctx) -> Result<()> {
    let p = c.home().join(".nahida-desktop").join("data.db");
    let db = sqlite(&p)?;
    db.execute_batch("
        CREATE TABLE game_paths (id TEXT PRIMARY KEY NOT NULL, game TEXT NOT NULL, legacy_name TEXT, modFolderPath TEXT NOT NULL, importer TEXT, linkedModFolderPath TEXT, gameInstallPath TEXT, gameExecutablePath TEXT, nteLauncherPath TEXT, \"order\" INTEGER NOT NULL DEFAULT 0);
        CREATE TABLE mod_presets (id TEXT PRIMARY KEY NOT NULL, game_id TEXT NOT NULL, name TEXT NOT NULL, description TEXT, item_count INTEGER NOT NULL DEFAULT 0, created_at TEXT NOT NULL DEFAULT '', updated_at TEXT NOT NULL DEFAULT '', version INTEGER NOT NULL DEFAULT 1);
        CREATE TABLE mod_preset_items (preset_id TEXT NOT NULL, mod_key TEXT NOT NULL, relative_path TEXT NOT NULL, group_relative_path TEXT NOT NULL, folder_name TEXT NOT NULL, is_enabled INTEGER NOT NULL, item_order INTEGER NOT NULL);")?;
    db.execute("INSERT INTO game_paths (id, game, modFolderPath, importer) VALUES ('g1', ?1, ?2, ?3)", params![c.game.importer, c.mods_str(), c.game.importer])?;
    db.execute("INSERT INTO mod_presets (id, game_id, name) VALUES ('p1', 'g1', 'Daily'), ('p2', 'g1', 'Weekend')", [])?;
    for (i, m) in c.each() {
        c.mod_at(&c.mods.join(m.character).join(named(&m.name, m.on, "DISABLED ")), &m, true)?;
        let rel = format!("{}/{}", m.character, m.name);
        db.execute("INSERT INTO mod_preset_items VALUES ('p1', ?1, ?1, ?2, ?3, ?4, ?5)", params![rel, m.character, m.name, m.on, i as i64])?;
        db.execute("INSERT INTO mod_preset_items VALUES ('p2', ?1, ?1, ?2, ?3, ?4, ?5)", params![rel, m.character, m.name, i % 4 == 1, i as i64])?;
    }
    c.own(p);
    Ok(())
}

/// d3dxSkinManage: the portable program on the Desktop, one user for the game with its index, its own 3DMigoto in
/// `work\` (loaded mods `Mods\<SHA>`, a few unloaded ones kept as `disabled-<SHA>`), and every mod as an archive in
/// `resources\mods` with its picture in `resources\preview`.
fn d3dxsm(c: &mut Ctx) -> Result<()> {
    let root = c.home().join("Desktop").join("d3dxSkinManage");
    let user = root.join("home").join(c.game.short);
    let work = user.join("work");
    fs::create_dir_all(work.join("Mods"))?;
    fs::write(work.join("d3dx.ini"), format!("[Loader]\ntarget = {}\n", c.game.exe_names.first().copied().unwrap_or_default()))?;
    let game_path = super::game_dir(&c.root, c.game).join(c.game.exe_names.first().copied().unwrap_or_default());
    c.own_json(&user.join("configuration"), &json!({ ".con_is_configuration": true, ".con_read_only": false, "GamePath": game_path.to_string_lossy() }))?;
    fs::create_dir_all(user.join("classification"))?;
    let mut index = serde_json::Map::new();
    for (i, m) in c.each() {
        let sha = format!("{:040x}", 0xd3d0_0000u64 + i as u64);
        zip_mod(&root.join("resources").join("mods").join(&sha), &m)?;
        if m.picture { let p = root.join("resources").join("preview"); fs::create_dir_all(&p)?; fs::write(p.join(format!("{sha}.png")), TINY_PNG)?; }
        if m.on { c.mod_at(&work.join("Mods").join(&sha), &m, false)?; }
        else if i % 3 == 1 { c.mod_at(&work.join("Mods").join(format!("disabled-{sha}")), &m, false)?; }
        else { c.made += 1; }
        index.insert(sha, json!({ "object": m.character, "type": "7z", "name": m.name, "author": m.author, "explain": format!("{} look", m.tag), "tags": [m.tag], "grading": if m.adult { "R" } else { "G" } }));
    }
    c.own_json(&user.join("modsIndex").join("local.json"), &json!({ "information": { "name": "local" }, "mods": index }))?;
    Ok(())
}
