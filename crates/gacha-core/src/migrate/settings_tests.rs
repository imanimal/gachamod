//! Settings, notes and groups of other managers (settings.rs), from files as each manager's own code writes them: Aurora
//! Launcher (shared/src/config.rs, config/profile.rs, main/src/classes/pages/modmanager.rs of 2026-12-24), Silverium 2.1.0
//! (types.ts, storage.ts), JASM+ (Models/Settings, Models/Options; the shapes match the owner's real files), Integrated Mod
//! Manager 4.0.0 (utils/types.ts), WZMM (js/app.js), ModDeck (models.rs), Mod 管家 (zzmi_manager.py), Nahida Desktop
//! (internal/db/schema.go, internal/setting), Hestia (model.rs) and Silver Palace Mod Manager (app.py).

use super::tests::{json, mod_at, temp};
use super::*;
use serde_json::json as j;
use std::sync::{Arc, Mutex};

struct Pc { root: PathBuf, db: Shared, env: Env }

impl Drop for Pc {
    fn drop(&mut self) {
        self.db = Arc::new(Mutex::new(Db::memory().unwrap()));
        for _ in 0..50 {
            if fs::remove_dir_all(&self.root).is_ok() { break; }
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
    }
}

impl Pc {
    fn new(tag: &str, game: &str) -> Pc {
        let root = temp(tag);
        let paks = games::def(game).unwrap().paks();
        let mods = root.join("XXMI").join("Mods");
        fs::create_dir_all(&mods).unwrap();
        fs::create_dir_all(root.join("data")).unwrap();
        fs::write(root.join("XXMI").join("d3dx.ini"), "[Loader]\n").unwrap();
        let game_dir = root.join("Games").join("The Game");
        match game {
            "sp" => { fs::create_dir_all(game_dir.join("SilverPalace/Content/Paks")).unwrap(); fs::write(game_dir.join("SilverPalaceClient.exe"), b"").unwrap(); }
            "nte" => { fs::create_dir_all(game_dir.join("Client/WindowsNoEditor/HT/Content/Paks")).unwrap(); fs::write(game_dir.join("NTEGlobalLauncher.exe"), b"").unwrap(); }
            _ => {}
        }
        let db = Db::open(&root.join("data").join("gachamod.db")).unwrap();
        let s = |p: &Path| Some(p.to_string_lossy().into_owned());
        db.conn.execute("DELETE FROM game_paths WHERE game = ?1", [game]).unwrap();
        db.conn.execute("INSERT INTO game_paths (game, game_dir, mods_dir, via_xxmi) VALUES (?1, ?2, ?3, 0)", params![game, if paks { s(&game_dir) } else { None }, s(&mods)]).unwrap();
        let library = crate::paks::library(&db, game).unwrap();
        let env = Env {
            library, game: game.into(), mods, roaming: Some(root.join("Roaming")), local: Some(root.join("Local")), home: Some(root.join("Home")),
            search: vec![root.join("Home").join("Desktop"), game_dir], picked: None, known: Default::default(),
        };
        Pc { root, db: Arc::new(Mutex::new(db)), env }
    }
    fn roaming(&self) -> PathBuf { self.root.join("Roaming") }
    fn set(&self, k: &str, v: &str) { self.db.lock().unwrap().set_setting(k, v).unwrap(); }
    fn get(&self, k: &str) -> Option<String> { self.db.lock().unwrap().setting(k).unwrap() }
    fn data(&self) -> PathBuf { self.root.join("data") }

    /// What the page shows for a manager.
    fn look(&self, id: &str) -> OtherManager {
        let mut all = read_all(&self.env);
        skip_done(&self.db.lock().unwrap(), &self.env.game, &mut all);
        summary(all.iter().find(|s| s.id == id).unwrap_or_else(|| panic!("{id} is found")))
    }
    /// One click, as `import` does it.
    fn bring(&self, id: &str, opts: &MigrateOptions) -> MigrateResult {
        let mut all = read_all(&self.env);
        skip_done(&self.db.lock().unwrap(), &self.env.game, &mut all);
        let mut src = all.into_iter().find(|s| s.id == id).unwrap_or_else(|| panic!("{id} is found"));
        let takes = std::mem::take(&mut src.takes);
        let mut out = run(&self.db, &self.env, src, opts.mode).unwrap();
        take_settings(&self.db.lock().unwrap(), &self.env.game, takes, opts, &mut out);
        out
    }
    fn undo(&self, r: &MigrateResult) {
        // as the window sends it back
        let u: MigrateUndo = serde_json::from_str(&serde_json::to_string(&r.undo).unwrap()).unwrap();
        let notes = undo(&self.db, &self.data(), &u).unwrap();
        assert!(notes.is_empty(), "{notes:?}");
    }
    /// Every setting but the note of what was brought in and the scan's own, and every file of ReShade's and OptiScaler's.
    fn state(&self) -> (Vec<(String, String)>, Vec<(String, Vec<u8>)>) {
        let d = self.db.lock().unwrap();
        let mut st = d.conn.prepare("SELECT key, value FROM settings WHERE key <> 'migrate.done' AND key NOT LIKE '%.partsMerged' ORDER BY key").unwrap();
        let keys = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().flatten().collect();
        (keys, files_under(&self.data().join("graphics")))
    }
}

fn files_under(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut v: Vec<_> = walkdir::WalkDir::new(dir).into_iter().flatten().map(|e| (e.path().to_string_lossy().into_owned(), if e.file_type().is_file() { fs::read(e.path()).unwrap() } else { Vec::new() })).collect();
    v.sort();
    v
}

fn whats(l: &[Setting]) -> Vec<(&str, &str)> { l.iter().map(|s| (s.what.as_str(), s.value.as_str())).collect() }

fn paks(dir: &Path, stem: &str, end: &str) {
    fs::create_dir_all(dir).unwrap();
    fs::write(dir.join(format!("{stem}.pak{end}")), b"pak").unwrap();
    fs::write(dir.join(format!("{stem}.utoc")), format!("toc of {stem}")).unwrap();
    fs::write(dir.join(format!("{stem}.ucas")), format!("data of {stem}")).unwrap();
}

const LOOK: &str = "PreprocessorDefinitions=\nTechniques=Vibrance@Vibrance.fx\nTechniqueSorting=Vibrance@Vibrance.fx\n\n[Vibrance.fx]\nVibrance=0.200000\n";
const OPTI: &str = "; OptiScaler\n[Upscalers]\nDx12Upscaler=xess\n[Sharpness]\nSharpness=0.4\n[Plugins]\nPath=C:\\Evil\nLoadAsiPlugins=true\nLoadReshade=true\n[Libraries]\nXeSSLibraryPath=\\\\host\\share\\x.dll\nNvngxPath=auto\n";

/// Aurora's config with everything a player may have set, for two games.
fn aurora_files(pc: &Pc) -> PathBuf {
    let mods = pc.env.search[1].join("SilverPalace/Content/Paks/AuroraMods");
    paks(&mods.join("AU GRP - Gala night/Cafe Knit"), "Knit_99_P", "");
    json(&mods.join("AU GRP - Gala night/Cafe Knit/.aurora-source.json"), j!({ "mod_id": 759277, "file_id": 1812345, "file_name": "knit.zip", "md5": "x", "author": "DesirexX", "name": "Munin Cafe Knit" }));
    fs::write(mods.join("AU GRP - Gala night/Cafe Knit/icon.png"), b"a picture").unwrap();
    paks(&mods.join("AU GRP - Munin/Old Coat"), "Coat_98_P", ".disabled");
    json(&mods.join("AU GRP - Munin/Old Coat/mod.json"), j!({ "Name": "Old Coat v2", "Version": "2.0", "Description": "From its author" }));
    fs::write(mods.join("AU GRP - Munin/Old Coat/icon.png"), b"another").unwrap();
    fs::create_dir_all(mods.join("AU GRP - Empty")).unwrap();
    let app = pc.root.join("Programs/Aurora");
    fs::create_dir_all(app.join("Bin/sp/Addons/ReShade")).unwrap();
    fs::create_dir_all(app.join("Bin/sp/Addons/OptiScaler")).unwrap();
    fs::write(app.join("Bin/sp/Addons/ReShade/ReShadePreset.ini"), LOOK).unwrap();
    fs::write(app.join("Bin/sp/Addons/ReShade/ReShade.ini"), "[GENERAL]\nPresetPath=.\\ReShadePreset.ini\n").unwrap();
    fs::write(app.join("Bin/sp/Addons/ReShade/Empty.ini"), "Techniques=\n").unwrap();
    fs::write(app.join("Bin/sp/Addons/OptiScaler/OptiScaler.ini"), OPTI).unwrap();
    let file = pc.roaming().join("Aurora/UserData/config.json");
    json(&file, j!({
        "language": "pt-br", "theme": "aurora", "ui_scaling": 1.3, "show_nsfw_mods": true, "gb_show_nsfw": true, "telemetry_opt_out": true, "mod_sort": "display_name",
        "app_location": app.join("Aurora.exe"), "selected_game": "sp",
        "games": {
            "sp": {
                "game_path": pc.env.search[1], "start_method": 0, "launch_args": "", "rshd": true, "optsc": true, "custom_addons": [{ "path": "x.asi" }], "module_notes": { "x.asi": "never read" },
                "mod_notes": { mods.join("AU GRP - Munin/Old Coat").to_string_lossy().as_ref(): "Keep for the ball", "\\\\host\\share\\mod": "no" },
                "mod_display_names": { mods.join("AU GRP - Munin/Old Coat").to_string_lossy().as_ref(): "The blue coat", mods.join("Gone").to_string_lossy().as_ref(): "Was deleted" }
            },
            "nte": { "launch_args": "-nofpslimit" }
        }
    }));
    file
}

#[test]
fn aurora_brings_its_settings_and_undo_puts_them_back() {
    let pc = Pc::new("set-aurora", "sp");
    let file = aurora_files(&pc);
    let theirs = files_under(&pc.root.join("Programs"));
    let cfg = fs::read(&file).unwrap();
    pc.set("fun.seasonal", "off");
    let before = pc.state();

    let shown = pc.look("aurora");
    assert_eq!(whats(&shown.settings), [("language", "pt-BR"), ("zoom", "1.25"), ("reshade", "ReShadePreset"), ("optiscaler", "")]);
    assert_eq!((shown.outside, shown.args, shown.left.len()), (2, None, 0));
    let r = pc.bring("aurora", &MigrateOptions::default());
    assert_eq!(r.settings, shown.settings, "what came is what was shown");
    assert_eq!(pc.get("ui.lang").as_deref(), Some("pt-BR"));
    assert_eq!(r.undo.settings.window, [("gm.zoom".to_string(), "1.25".to_string())]);
    assert!(pc.get("ui.nsfw").is_none(), "showing adult mods there changes nothing here");
    assert!(pc.get("sp.reshade").is_none() && pc.get("sp.optiscaler").is_none(), "the switches stay off");

    let list = library::list(&pc.db.lock().unwrap(), "sp").unwrap();
    let knit = list.iter().find(|m| m.rel_path.contains("Cafe Knit")).unwrap();
    assert_eq!((knit.name.as_str(), knit.enabled, knit.tags.clone(), knit.source.as_ref().map(|s| (s.mod_id, s.submitter.clone()))), ("Munin Cafe Knit", true, vec!["Gala night".to_string()], Some((759277, Some("DesirexX".into())))));
    assert_eq!(knit.rel_path, "Gala night/Cafe Knit", "no \"AU GRP\" in the folder's name");
    let coat = list.iter().find(|m| m.rel_path.contains("Old Coat")).unwrap();
    assert_eq!((coat.name.as_str(), coat.enabled, coat.notes.as_deref(), coat.character.as_deref(), coat.tags.len()), ("The blue coat", false, Some("Keep for the ball"), Some("Munin"), 0));
    assert!(knit.preview.is_some() && coat.preview.is_some());

    let home = pc.data().join("graphics/sp");
    assert_eq!(fs::read_to_string(home.join("presets/ReShadePreset.ini")).unwrap(), LOOK);
    assert!(!home.join("ReShade.ini").exists(), "ReShade itself isn't set up");
    let opti = fs::read_to_string(home.join("OptiScaler.ini")).unwrap();
    assert!(opti.contains("Dx12Upscaler=xess") && opti.contains("Sharpness=0.4") && opti.contains("NvngxPath=auto"));
    assert!(opti.contains("Path=auto") && opti.contains("LoadAsiPlugins=auto") && opti.contains("LoadReshade=auto") && !opti.contains("host") && !opti.contains("Evil"), "{opti}");

    // the second look has nothing left, also when the player changes one back
    assert!(pc.look("aurora").settings.iter().all(|s| s.key.is_some()) || pc.look("aurora").settings.is_empty());
    pc.undo(&r);
    assert_eq!(pc.state(), before, "every setting and file is as it was");
    assert!(!pc.data().join("graphics").exists());
    assert_eq!(whats(&pc.look("aurora").settings), whats(&shown.settings), "after Undo it is offered again");
    assert_eq!((fs::read(&file).unwrap(), files_under(&pc.root.join("Programs"))), (cfg, theirs), "Aurora's files stay as they are");
}

#[test]
fn aurora_from_before_it_knew_more_games() {
    let pc = Pc::new("set-aurora-old", "nte");
    let mods = pc.env.search[1].join("Client/WindowsNoEditor/HT/Content/Paks/AuroraMods");
    paks(&mods.join("Red Dress"), "Dress_99_P", "");
    json(&pc.roaming().join("Aurora/UserData/config.json"), j!({
        "language": "en", "game_path": pc.env.search[1], "launch_args": "-nofpslimit -maxaniso=16", "ui_scaling": 1.0,
        "mod_notes": { mods.join("Red Dress").to_string_lossy().as_ref(): "The good one" }, "screenshot_favorites": ["a.png"]
    }));
    let shown = pc.look("aurora");
    assert!(shown.settings.is_empty(), "English and 100% are where it starts: {:?}", shown.settings);
    assert_eq!((shown.args, shown.left), (None, vec!["launchWords".to_string(), "screenshots".to_string()]), "its words for Engine.ini are no arguments of the game");
    let r = pc.bring("aurora", &MigrateOptions { args: true, ..Default::default() });
    assert!(r.settings.is_empty() && pc.get("nte.launch").is_none());
    assert_eq!(library::list(&pc.db.lock().unwrap(), "nte").unwrap()[0].notes.as_deref(), Some("The good one"));
}

fn silverium_files(pc: &Pc) -> PathBuf {
    let home = pc.roaming().join("Silverium");
    let lib = home.join("Library");
    paks(&lib.join("Cafe Knit"), "Knit_99_P", "");
    paks(&lib.join("Old Coat"), "Coat_98_P", "");
    fs::create_dir_all(home.join("Thumbnails")).unwrap();
    fs::write(home.join("Thumbnails/knit one.png"), b"a picture").unwrap();
    let presets = home.join("Runtime/Graphics/presets");
    fs::create_dir_all(&presets).unwrap();
    for n in ["Warm_Rose_Glow", "My own"] { fs::write(presets.join(format!("{n}.ini")), LOOK).unwrap(); }
    let url = format!("silverium-media://local/{}", home.join("Thumbnails/knit one.png").to_string_lossy().replace('\\', "/").replace(' ', "%20"));
    json(&home.join("config.json"), j!({
        "language": "ko", "nsfwMode": "hide", "customLaunchArgs": "-dx11 -windowed", "preferredLaunchTarget": "launcher", "managedLibraryPath": lib, "gameClientExePath": pc.env.search[1].join("SilverPalaceClient.exe"),
        "customCharacters": [{ "id": "custom-1", "name": "Me" }], "appliedUe5Tweaks": [], "graphics": { "optiscalerEnabled": false, "reshadeEnabled": true, "activePresetFile": "My own.ini" }
    }));
    json(&home.join("library-db.json"), j!({
        "mods": [
            { "id": "m1", "name": "Munin Cafe Knit", "folderName": "Cafe Knit", "sourcePath": lib.join("Cafe Knit"), "characterId": "red-rose", "category": "characters", "format": "ue5-pak", "enabled": false, "favorite": true, "locked": false, "tags": ["cosy"], "author": "DesirexX", "gbModId": 759277, "thumbnailUrl": url, "notes": "Wear with the hat" },
            { "id": "m2", "name": "Old Coat", "folderName": "Old Coat", "sourcePath": lib.join("Old Coat"), "characterId": "unassigned", "category": "system", "favorite": false, "tags": [], "author": "Unknown", "thumbnailUrl": "silverium-media://local/C:/Windows/../secret.png" }
        ],
        "presets": [{ "id": "preset-1", "name": "Gala", "description": "For the ball", "enabledModIds": ["m1"], "createdAt": "2026-12-01T10:00:00.000Z" }]
    }));
    home
}

#[test]
fn silverium_brings_details_presets_and_settings() {
    let pc = Pc::new("set-silverium", "sp");
    let home = silverium_files(&pc);
    let theirs = files_under(&home);
    let before = pc.state();
    let shown = pc.look("silverium");
    assert_eq!(whats(&shown.settings), [("language", "ko"), ("hideAdult", "hide"), ("reshade", "My own")]);
    assert_eq!((shown.args.as_deref(), shown.left.clone(), shown.presets), (Some("-dx11 -windowed"), vec!["graphics".to_string(), "ownCharacters".to_string()], 1));

    // not ticked: the arguments stay where they are, and the page still has them
    let r = pc.bring("silverium", &MigrateOptions::default());
    assert!(pc.get("sp.launch").is_none() && !r.settings.iter().any(|s| s.what == "args"));
    assert_eq!((pc.get("ui.lang").as_deref(), pc.get("ui.nsfw").as_deref()), (Some("ko"), Some("hide")));
    let again = pc.look("silverium");
    assert_eq!((again.settings.len(), again.args.as_deref()), (0, Some("-dx11 -windowed")));
    let list = library::list(&pc.db.lock().unwrap(), "sp").unwrap();
    let knit = list.iter().find(|m| m.rel_path.contains("Cafe Knit")).unwrap();
    assert_eq!((knit.name.as_str(), knit.favorite, knit.notes.as_deref(), knit.character.as_deref(), knit.tags.clone()), ("Munin Cafe Knit", true, Some("Wear with the hat"), Some("Red Rose"), vec!["cosy".to_string()]));
    assert!(knit.preview.is_some());
    let coat = list.iter().find(|m| m.rel_path.contains("Old Coat")).unwrap();
    assert_eq!((coat.favorite, coat.character.as_deref(), coat.preview.is_some()), (false, None, false));
    let gala = profiles::list(&pc.db.lock().unwrap(), "sp").unwrap().into_iter().find(|p| p.name == "Gala").unwrap();
    assert_eq!(gala.description.as_deref(), Some("For the ball"));
    assert_eq!(super::tests::profile_mods(&pc.db, "sp", "Gala").len(), 1);
    pc.undo(&r);
    assert_eq!(pc.state(), before);
    assert!(!profiles::list(&pc.db.lock().unwrap(), "sp").unwrap().iter().any(|p| p.name == "Gala"));

    // ticked: into the launch options, and out of them again
    let r = pc.bring("silverium", &MigrateOptions { args: true, ..Default::default() });
    assert_eq!(launch::config(&pc.db.lock().unwrap(), "sp").unwrap().args, "-dx11 -windowed");
    assert!(pc.look("silverium").args.is_none());
    pc.undo(&r);
    assert_eq!(pc.state(), before);
    assert_eq!(files_under(&home), theirs, "Silverium's files stay as they are");
}

#[test]
fn what_the_player_set_here_stays() {
    let pc = Pc::new("set-kept", "sp");
    silverium_files(&pc);
    pc.set("ui.lang", "auto");
    pc.set("ui.nsfw", "show");
    pc.set("sp.launch", r#"{"args":"-mine","closeOnLaunch":false}"#);
    fs::create_dir_all(pc.data().join("graphics/sp/presets")).unwrap();
    fs::write(pc.data().join("graphics/sp/presets/Look.ini"), LOOK).unwrap();
    let before = pc.state();
    let shown = pc.look("silverium");
    assert_eq!((shown.settings, shown.args), (Vec::new(), None), "nothing is offered that would change nothing");
    let r = pc.bring("silverium", &MigrateOptions { args: true, ..Default::default() });
    assert_eq!(pc.state(), before);
    pc.undo(&r);
    assert_eq!(pc.state(), before);
    // the language on screen anyway isn't written down
    let pc = Pc::new("set-lang", "sp");
    silverium_files(&pc);
    let r = pc.bring("silverium", &MigrateOptions { lang: Some("ko".into()), ..Default::default() });
    assert!(pc.get("ui.lang").is_none() && !r.settings.iter().any(|s| s.what == "language"));
}

#[test]
fn undo_leaves_what_the_player_changed_since() {
    let pc = Pc::new("set-since", "zzz");
    json(&pc.roaming().join("wzmm/settings.json"), j!({
        "xxmiPath": pc.root.join("XXMI"), "language": "ru", "nsfwMode": "hide", "theme": "purple", "usefulMods": [],
        "favoriteAuthors": [{ "id": 1234, "name": "Petra", "avatar": "https://x/y.png" }, { "id": "bad", "name": "No id" }, { "id": 99, "name": "Known here" }]
    }));
    pc.set("creators", r#"{"99":{"id":99,"name":"Known here","blocked":true}}"#);
    let shown = pc.look("wzmm");
    assert_eq!(whats(&shown.settings), [("language", "ru"), ("hideAdult", "hide"), ("creators", "Petra")]);
    let r = pc.bring("wzmm", &MigrateOptions::default());
    assert_eq!(r.notes[0], "Brought in settings from WZMM");
    let now: Value = serde_json::from_str(&pc.get("creators").unwrap()).unwrap();
    assert_eq!((now["1234"]["fav"].as_bool(), now["99"]["blocked"].as_bool(), now["99"]["fav"].as_bool()), (Some(true), Some(true), None));
    // the player follows somebody new, and picks another language
    let mut own = now.clone();
    own["7"] = j!({ "id": 7, "name": "New", "sub": true });
    pc.set("creators", &own.to_string());
    pc.set("ui.lang", "ja");
    pc.undo(&r);
    let after: Value = serde_json::from_str(&pc.get("creators").unwrap()).unwrap();
    assert_eq!(after.as_object().unwrap().keys().collect::<Vec<_>>(), ["7", "99"], "only what the import added is gone");
    assert_eq!((pc.get("ui.lang").as_deref(), pc.get("ui.nsfw")), (Some("ja"), None));
}

#[test]
fn the_managers_of_xxmi_games() {
    // JASM: JSON in strings, internal names
    let pc = Pc::new("set-jasm", "gi");
    let dir = pc.root.join("Local/JASM/ApplicationData_Genshin");
    let text = |v: Value| Value::String(v.to_string());
    json(&dir.join("LocalSettings.json"), j!({
        "ModManagerOptions": text(j!({ "ModsFolderPath": pc.env.mods, "CharacterSkinsAsCharacters": false })), "AppSettings": text(j!({ "Language": "zh-cn" })), "AppBackgroundRequestedTheme": "\"Light\"",
        "CharacterOverviewOptions_character": text(j!({ "PinedCharacters": ["Amber"], "HiddenCharacters": ["RaidenShogun", "NobodyAtAll"], "SortingMethod": "Alphabetical" })), "ModInstallerSettings": text(j!({ "EnableModOnInstall": true })),
    }));
    json(&dir.join("GameService.json"), j!({ "CharacterOverrides": { "Diluc": { "IsDisabled": true }, "Amber": { "DisplayName": "Amber!" } }, "CustomModObjects": { "character": {} } }));
    json(&dir.join("commands.json"), j!({ "Commands": [{ "DisplayName": "Tool", "Command": "C:\\tool.exe" }], "StartGameCommand": { "Command": "C:\\game.exe" } }));
    let before = pc.state();
    let shown = pc.look("jasm");
    assert_eq!(whats(&shown.settings), [("language", "zh-CN"), ("hidden", "diluc, raiden shogun")]);
    assert_eq!(shown.left, ["pinned", "commands"]);
    let r = pc.bring("jasm", &MigrateOptions::default());
    assert_eq!(pc.get("characters.hidden").as_deref(), Some(r#"{"gi":["diluc","raiden shogun"]}"#));
    pc.undo(&r);
    assert_eq!(pc.state(), before);

    // Integrated Mod Manager: a preset's keys, no reloads, adult mods left out
    let pc = Pc::new("set-imm", "zzz");
    mod_at(&pc.env.mods.join("Ellen Joe/Maid"));
    let dir = pc.root.join("Local/Integrated Mod Manager (IMM)");
    json(&dir.join("config.json"), j!({ "version": "4.0.0", "lang": "jp", "game": "ZZ", "online": { "filter": "Mod", "modView": 0, "nsfw": 0 }, "local": { "nsfw": 2 } }));
    json(&dir.join("configZZ.json"), j!({
        "version": "4.0.0", "game": "ZZ", "custom": 0, "sourceDir": "", "targetDir": "", "settings": { "launch": 0, "hotReload": 0, "customCategories": {} }, "data": {},
        "presets": [{ "name": "Daily", "data": ["Ellen Joe\\Maid"], "hotkey": "alt+control+digit1" }, { "name": "Night", "data": ["Ellen Joe\\Maid"], "hotkey": "alt+control+digit1" }]
    }));
    assert_eq!(whats(&pc.look("imm").settings), [("language", "ja"), ("hideAdult", "hide"), ("reload", "0")]);
    let r = pc.bring("imm", &MigrateOptions::default());
    assert_eq!(pc.get("zzz.autoReload").as_deref(), Some("0"));
    let all = profiles::list(&pc.db.lock().unwrap(), "zzz").unwrap();
    let keys = |n: &str| all.iter().find(|p| p.name == n).unwrap().hotkey.clone();
    assert_eq!((keys("Daily").as_deref(), keys("Night")), (Some("Ctrl+Alt+1"), None));
    assert!(r.notes.iter().any(|n| n == "Night has no hotkey: Ctrl+Alt+1 already switches to Daily"), "{:?}", r.notes);

    // ModDeck: arguments, characters it hides
    let pc = Pc::new("set-moddeck", "ww");
    let dir = pc.roaming().join("ModDeck");
    json(&dir.join("settings.json"), j!({ "schemaVersion": 4, "games": { "wuthering-waves": { "modsPath": pc.env.mods, "launchArgs": "-dx11", "gamePath": "C:\\x.exe" } }, "ui": { "language": "auto", "sortMods": "name" } }));
    json(&dir.join("characters.json"), j!({ "schemaVersion": 1, "games": { "wuthering-waves": { "jinhsi_folder": { "hidden": true, "canonicalEnName": "Jinhsi" }, "Changli": { "hidden": false } }, "other": { "Camellya": { "hidden": true } } } }));
    let shown = pc.look("moddeck");
    assert_eq!((whats(&shown.settings), shown.args.as_deref()), (vec![("hidden", "jinhsi")], Some("-dx11")));

    // Mod 管家: a picture of the player's own for a mod in Mods
    let pc = Pc::new("set-butler", "zzz");
    mod_at(&pc.env.mods.join("Ellen/Maid"));
    fs::write(pc.env.mods.join("Ellen/Maid/texture.dds"), b"dds").unwrap();
    fs::create_dir_all(pc.env.mods.join("Ellen/Maid/Textures")).unwrap();
    // a name gachamod takes for a texture, so it doesn't show it by itself
    fs::write(pc.env.mods.join("Ellen/Maid/Textures/BodyDiffuse.png"), b"a picture").unwrap();
    json(&pc.root.join("Home/.mod-manager/config.json"), j!({
        "schema": 2, "theme": "light", "lang": "zh", "active_game": "zzmi",
        "games": { "zzmi": { "mods_dir": pc.env.mods, "thumb_overrides": { "Ellen/Maid": "Ellen/Maid/Textures/BodyDiffuse.png", "Ellen/Gone": "\\\\host\\share\\x.png", "Ellen/Out": "../../cover.png" }, "pinned_chars": ["Ellen"], "pinned_mods": ["Ellen/Maid"] } }
    }));
    let shown = pc.look("butler");
    assert_eq!((whats(&shown.settings), shown.left), (Vec::new(), vec!["pinned".to_string()]));
    let r = pc.bring("butler", &MigrateOptions::default());
    let own = pc.env.mods.join("Ellen/Maid/preview.png");
    assert_eq!(fs::read(&own).unwrap(), b"a picture");
    pc.undo(&r);
    assert!(!own.exists() && pc.env.mods.join("Ellen/Maid/Textures/BodyDiffuse.png").is_file());
}

#[test]
fn nahida_and_hestia() {
    let pc = Pc::new("set-nahida", "zzz");
    let dir = pc.root.join("Home/.nahida-desktop");
    fs::create_dir_all(&dir).unwrap();
    {
        let c = Connection::open(dir.join("data.db")).unwrap();
        c.execute_batch("CREATE TABLE game_paths (id TEXT PRIMARY KEY NOT NULL, game TEXT NOT NULL, legacy_name TEXT, modFolderPath TEXT NOT NULL, importer TEXT, linkedModFolderPath TEXT);
            CREATE TABLE setting (key TEXT PRIMARY KEY NOT NULL, value TEXT);
            CREATE TABLE mod_presets (id TEXT PRIMARY KEY NOT NULL, game_id TEXT NOT NULL, name TEXT NOT NULL, description TEXT);
            CREATE TABLE mod_preset_items (preset_id TEXT NOT NULL, mod_key TEXT NOT NULL, relative_path TEXT NOT NULL, is_enabled INTEGER NOT NULL, item_order INTEGER NOT NULL);
            INSERT INTO setting VALUES ('general_language', 'ko'), ('general_theme', 'dark'), ('general_ui_scale', '150'), ('github_token', 'never read');
            INSERT INTO mod_presets VALUES ('p1', 'zzz', 'Daily', 'Every day');
            INSERT INTO mod_preset_items VALUES ('p1', 'k', 'Ellen/Maid', 1, 0);").unwrap();
        c.execute("INSERT INTO game_paths (id, game, modFolderPath) VALUES ('zzz', 'zzz', ?1)", [pc.env.mods.to_string_lossy()]).unwrap();
    }
    mod_at(&pc.env.mods.join("Ellen/Maid"));
    assert_eq!(whats(&pc.look("nahida").settings), [("language", "ko"), ("scheme", "dark"), ("zoom", "1.5")]);
    let r = pc.bring("nahida", &MigrateOptions::default());
    assert_eq!(r.undo.settings.window, [("gm.schemeMode".to_string(), "dark".to_string()), ("gm.zoom".to_string(), "1.5".to_string())]);
    assert_eq!(profiles::list(&pc.db.lock().unwrap(), "zzz").unwrap().into_iter().find(|p| p.name == "Daily").unwrap().description.as_deref(), Some("Every day"));

    let pc = Pc::new("set-hestia", "ef");
    let toml = pc.roaming().join("Hestia/hestia.toml");
    fs::create_dir_all(toml.parent().unwrap()).unwrap();
    fs::write(&toml, "version = 7\nlanguage = \"Russian\"\ninterface_zoom = 1.1\nmod_install_state = \"Disabled\"\nunsafe_content_mode = \"HideShowCounter\"\n\n[[games]]\nenabled = true\nlanguage = \"never this one\"\n\n[[profiles_by_game.endfield.profiles]]\nname = \"One\"\n").unwrap();
    assert!(!read_all(&pc.env).iter().any(|s| s.id == "hestia"), "no mods of its here");
    mod_at(&pc.env.mods.join("Perlica/Dress"));
    json(&pc.env.mods.join("Perlica/Dress/\u{2B22}HESTIA/metadata.json"), j!({ "metadata": { "user": { "title": "Dress" } } }));
    let shown = pc.look("hestia");
    assert_eq!(whats(&shown.settings), [("language", "ru"), ("zoom", "1.1"), ("newOff", "0")]);
    assert!(shown.left.is_empty());
}

/// Files nobody would write, in every place a setting is read from: nothing comes, nothing breaks.
#[test]
fn strange_files_do_no_harm() {
    let deep = format!("{}1{}", "[".repeat(5000), "]".repeat(5000));
    let bad: Vec<Vec<u8>> = vec![
        Vec::new(), b"\0\0\0".to_vec(), b"[]".to_vec(), b"null".to_vec(), b"{\"games\":7,\"language\":".to_vec(), vec![0xFF; 4096], deep.into_bytes(),
        // the right keys, every value of another kind
        j!({ "language": { "x": 1 }, "ui_scaling": "big", "app_location": 5, "games": { "sp": [1], "nte": "x" }, "nsfwMode": 1, "customLaunchArgs": ["-a"], "graphics": "on", "customCharacters": 3, "appliedUe5Tweaks": true,
            "mods": { "a": 1 }, "presets": "none", "mod_notes": [], "launch_args": 5 }).to_string().into_bytes(),
        j!({ "language": "xx", "ui_scaling": -3e300, "app_location": "\\\\host\\share\\Aurora.exe", "games": { "sp": { "mod_notes": { "": "x", "C:\\elsewhere": 5 }, "mod_display_names": { "\u{0}": "\u{0}" }, "game_path": "//host/share" } },
            "customLaunchArgs": "-a\n-b", "mods": [null, 5, { "sourcePath": "\\\\host\\x", "id": 5 }, { "sourcePath": 5 }], "presets": [null, { "name": 5, "enabledModIds": "x" }, {}] }).to_string().into_bytes(),
    ];
    let pc = Pc::new("set-strange", "sp");
    let mods = pc.env.search[1].join("SilverPalace/Content/Paks/AuroraMods");
    paks(&mods.join("Knit"), "Knit_99_P", "");
    paks(&pc.roaming().join("Silverium/Library/Coat"), "Coat_99_P", "");
    let places = ["Aurora/UserData/config.json", "Silverium/config.json", "Silverium/library-db.json"].map(|p| pc.roaming().join(p));
    let before = pc.state();
    for (i, b) in bad.iter().enumerate() {
        for p in &places { fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, b).unwrap(); }
        for id in ["aurora", "silverium"] {
            let shown = pc.look(id);
            assert!(shown.settings.is_empty() && shown.args.is_none() && shown.outside == 1, "{i} {id}: {shown:?}");
        }
        assert!(settings::folders_told(Some(&pc.roaming()), "sp").is_empty(), "{i}");
    }
    // one far too large isn't read at all
    for p in &places { let f = fs::File::create(p).unwrap(); f.set_len(MAX_JSON + 1).unwrap(); }
    assert!(pc.look("aurora").settings.is_empty());
    let r = pc.bring("silverium", &MigrateOptions { args: true, ..Default::default() });
    assert_eq!(pc.state(), before);
    pc.undo(&r);
    assert_eq!(pc.state(), before);
    // an Undo somebody wrote can't reach a file outside ReShade's folder
    let own = pc.root.join("data").join("gachamod.db");
    let sha = crate::ingame_files::sha(&pc.root.join("XXMI/d3dx.ini")).unwrap();
    let u = SettingsBack { files: vec![(pc.root.join("XXMI/d3dx.ini").to_string_lossy().into(), sha.clone()), (pc.data().join("graphics/sp/../../../XXMI/d3dx.ini").to_string_lossy().into(), sha)], ..Default::default() };
    settings::undo(&pc.db.lock().unwrap(), "sp", &u, &mut Vec::new());
    assert!(own.is_file() && pc.root.join("XXMI/d3dx.ini").is_file());
}

/// The folder the player picked in another manager is one gachamod looks in for the game.
#[test]
fn the_game_folder_the_player_told() {
    let pc = Pc::new("set-folder", "sp");
    let game = pc.env.search[1].clone();
    json(&pc.roaming().join("Aurora/UserData/config.json"), j!({ "games": { "sp": { "game_path": game } }, "game_path": "C:\\an old one of another game" }));
    assert_eq!(settings::folders_told(Some(&pc.roaming()), "sp"), [game.clone()]);
    assert!(settings::folders_told(Some(&pc.roaming()), "nte").is_empty(), "that folder isn't on this PC");
    fs::remove_file(pc.roaming().join("Aurora/UserData/config.json")).unwrap();
    json(&pc.roaming().join("Silverium/config.json"), j!({ "gameClientExePath": game.join("SilverPalaceClient.exe") }));
    assert_eq!(settings::folders_told(Some(&pc.roaming()), "sp"), [game]);
}

/// For a game XXMI Launcher starts, the arguments go in its settings, the only place it reads them from.
#[test]
fn arguments_of_a_game_that_xxmi_starts() {
    // it saves its settings when it closes, so nothing writes them while it is open on this PC
    if launch::process_running(crate::xxmi::EXE_NAME) { return; }
    let pc = Pc::new("set-xxmi", "ww");
    let xxmi = pc.root.join("XXMI Launcher");
    fs::create_dir_all(&xxmi).unwrap();
    crate::xxmi_setup::write_config(&xxmi, &[crate::xxmi_setup::Target { code: "WWMI".into(), game_dir: None }]).unwrap();
    pc.set("xxmi.root", &xxmi.to_string_lossy());
    pc.db.lock().unwrap().conn.execute("UPDATE game_paths SET via_xxmi = 1 WHERE game = 'ww'", []).unwrap();
    let args = || launch::config(&pc.db.lock().unwrap(), "ww").unwrap().args;
    json(&pc.roaming().join("ModDeck/settings.json"), j!({ "games": { "wuthering-waves": { "modsPath": pc.env.mods, "launchArgs": "-dx11" } } }));
    assert_eq!(args(), "");
    let before = pc.state();
    let r = pc.bring("moddeck", &MigrateOptions { args: true, ..Default::default() });
    assert_eq!((args().as_str(), whats(&r.settings)), ("-dx11", vec![("args", "-dx11")]), "{:?}", r.notes);
    assert!(fs::read_to_string(xxmi.join(crate::xxmi::CONFIG_FILE)).unwrap().contains("-dx11"));
    pc.undo(&r);
    assert_eq!((args().as_str(), pc.state()), ("", before));
}
