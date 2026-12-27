//! Files in the shape the managers' own code gives them, read from the program named at each test, with other names in
//! them. The fixtures are made after the same shapes; here are the parts a fixture doesn't have.

use super::tests::{find, json, mod_at, profile_mods, setup, temp};
use super::*;
use serde_json::json as j;

/// Every file below a folder, with its bytes, but for the one gachamod keeps in each mod it shows, also through a link.
fn files(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut v: Vec<_> = walkdir::WalkDir::new(dir).follow_links(false).into_iter().flatten().filter(|e| e.file_type().is_file() && e.file_name() != crate::model::SIDECAR_FILE).map(|e| (e.path().strip_prefix(dir).unwrap().to_string_lossy().into_owned(), fs::read(e.path()).unwrap())).collect();
    v.sort();
    v
}

/// XX Mod Manager 1.4.0: the setup for this game is one in `config`, mod.json has its stand-ins for what isn't set, a preset
/// goes by its file's name and takes in another, and one that was just made holds every mod's details and no mods.
#[test]
fn xxmm_1_4() {
    let root = temp("xx14");
    let (db, env) = setup("zzz", &root);
    let (lib, presets) = (root.join("Home/XX/source"), root.join("Home/XX/presets"));
    let mut ids = Vec::new();
    for (i, (folder, name, character, url, about)) in [("Beach Day", "Beach Day", "Ellen Joe", "https://gamebanana.com/mods/123456", "Two colours"), ("night_shift_v2", "Night Shift", "Unknown", "Unknown", "no description"), ("Old Coat", "Old Coat", "Jane Doe", "no url", "no description")].into_iter().enumerate() {
        let d = lib.join(folder);
        mod_at(&d);
        ids.push(format!("{:032x}", 0xabc0 + i));
        json(&d.join("mod.json"), j!({
            "author": "Unknown", "character": character, "url": url, "tags": [], "category": "Unknown", "description": about, "hotkeys": [{"key": "K", "description": "hat"}],
            "preview": "default.png", "id": ids[i], "location": d, "modName": name,
        }));
    }
    let preset = |file: &str, id: &str, name: &str, mods: &[&String], takes: &[&str]| json(&presets.join(file), j!({
        "id": id, "name": name, "location": presets.join(file), "description": "", "modIds": mods, "useExperimentalFeature": !takes.is_empty(), "experimentalFeatureConfig": {"inheritPresets": takes},
    }));
    preset("Daily.json", "p1", "Daily", &[&ids[0]], &["p3"]);
    preset("Party.json", "p2", "Named long ago", &[&ids[1]], &["p1", "gone"]);
    // the two take in each other
    preset("Rest.json", "p3", "Rest", &[&ids[2]], &["p1"]);
    json(&presets.join("Just made.json"), j!([{"index": 0, "id": ids[0], "modSourcePath": lib, "name": "Beach Day", "character": "Ellen Joe", "hotkeys": []}]));
    let home = root.join("Roaming/xx-mod-manager");
    json(&home.join("config.json"), j!({"firstLoad": false, "modSourcePath": root.join("Home/XX/genshin"), "modTargetPath": root.join("GIMI/Mods"), "presetPath": root.join("Home/XX/genshin presets")}));
    json(&home.join("config/Zenless/config.json"), j!({
        "firstLoad": false, "language": "en", "theme": "dark", "modSourcePath": lib, "modTargetPath": env.mods, "presetPath": presets, "ifStartWithLastPreset": true, "lastUsedPreset": "Daily",
        "bounds": {"width": 800, "height": 600, "x": -1, "y": -1}, "ifKeepModNameAsModFolderName": false, "ifUseTraditionalApply": false,
    }));
    assert!(make_link(&lib.join("Beach Day"), &env.mods.join("Beach Day")));
    let before = files(&root.join("Home"));

    let src = read_all(&env).into_iter().find(|s| s.id == "xxmm").expect("its setup in config is found");
    assert_eq!(src.presets.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Daily", "Just made", "Party", "Rest"]);
    let res = run(&db, &env, src, Mode::Copy).unwrap();
    assert_eq!(res.added.len(), 2, "{:?}", res.notes);
    let list = library::list(&db.lock().unwrap(), "zzz").unwrap();
    let names: Vec<(&str, bool, Option<u64>)> = { let mut v: Vec<_> = list.iter().map(|e| (e.name.as_str(), e.enabled, e.source.as_ref().map(|s| s.mod_id))).collect(); v.sort(); v };
    assert_eq!(names, [("Beach Day", true, Some(123456)), ("Night Shift", false, None), ("Old Coat", false, None)]);
    let all = ["Beach Day", "DISABLED Old Coat", "DISABLED night_shift_v2"];
    assert_eq!(profile_mods(&db, "zzz", "Party"), all, "its own, Daily's, and Rest's through Daily");
    assert_eq!(profile_mods(&db, "zzz", "Daily"), all[..2]);
    assert!(profile_mods(&db, "zzz", "Just made").is_empty());
    let night = list.iter().find(|e| e.name == "Night Shift").unwrap();
    assert!(night.notes.is_none() && night.preview.is_none(), "{night:?}");
    undo(&db, &root.join("data"), &res.undo).unwrap();
    assert!(files(&root.join("Home")) == before, "its own folder is as it was");
    fs::remove_dir_all(&root).unwrap();
}

/// SkinSelectImpact 8.2: `ZZ_Presets.json` as its preset window saves it, and its own KeyViewer in Mods, which is no mod.
#[test]
fn ssi_8_2() {
    let root = temp("ssi82");
    let (db, env) = setup("zzz", &root);
    let home = env.mods.join("SkinSelectImpact");
    mod_at(&home.join("Ellen Joe/Beach Day"));
    mod_at(&home.join("Jane Doe/DISABLED Old Coat"));
    fs::write(home.join("Jane Doe/DISABLED Old Coat/SSI.txt"), "Url = https://gamebanana.com/mods/77\r\nRandomize = False\r\nNotes = two\r\nlines").unwrap();
    fs::create_dir_all(home.join("AdditionalFiles_SSI/KeyViewer")).unwrap();
    fs::write(home.join("AdditionalFiles_SSI/KeyViewer/ShowKeys.ini"), "[Constants]\r\nglobal $character = 0\r\n").unwrap();
    let data = root.join("Home/Desktop/SkinSelectImpact/Data");
    json(&data.join("App_Settings.json"), j!({"ScaleApplication": 1.0, "GS_Mods_Path": "", "ZZ_Mods_Path": env.mods, "CurrentGameKey": "ZZ"}));
    json(&data.join("ZZ_Presets.json"), j!([
        {"Name": "Main team", "Mods": ["Ellen Joe/Beach Day", "Jane Doe/Old Coat"], "ModsDisplay": "Ellen Joe/Beach Day; Jane Doe/Old Coat"},
        {"Name": "Gone", "Mods": ["Ellen Joe/Deleted"], "ModsDisplay": "Ellen Joe/Deleted"},
        {"Name": "Nothing", "Mods": [], "ModsDisplay": ""},
    ]));
    let src = read_all(&env).into_iter().find(|s| s.id == "ssi").unwrap();
    let res = run(&db, &env, src, Mode::Copy).unwrap();
    assert_eq!(res.profiles, ["Main team"], "{:?}", res.notes);
    assert_eq!(profile_mods(&db, "zzz", "Main team"), ["SkinSelectImpact/Ellen Joe/Beach Day", "SkinSelectImpact/Jane Doe/DISABLED Old Coat"]);
    assert!(res.notes.iter().any(|n| n.contains("Gone")), "{:?}", res.notes);
    let list = library::list(&db.lock().unwrap(), "zzz").unwrap();
    assert_eq!(list.len(), 2, "{:?}", list.iter().map(|e| &e.rel_path).collect::<Vec<_>>());
    let coat = list.iter().find(|e| e.name == "Old Coat").unwrap();
    assert_eq!((coat.source.as_ref().map(|s| s.mod_id), coat.notes.as_deref(), coat.character.as_deref()), (Some(77), Some("two\nlines"), Some("Jane Doe")));
    fs::remove_dir_all(&root).unwrap();
}

/// Integrated Mod Manager 4.0.0 with a "Source Dir" of its own: Mods has only links to what is on. All of its mods come in, not its
/// restore points, with its heart, adult mark, note and presets, its folder stays as it is, and Undo takes them back.
#[test]
fn imm_4_with_a_source_folder() {
    let root = temp("imm4src");
    let (db, env) = setup("zzz", &root);
    let own = root.join("Other drive/My mods");
    let store = own.join(crate::imm::STORE);
    for m in ["Ellen Joe/Beach Day", "Jane Doe/Old Coat", "Uncategorized/HUD", "RESTORE/RESTORE-1790000000000/Ellen Joe/Beach Day", "IGNORE/Mine"] { mod_at(&store.join(m)); }
    fs::write(store.join("Jane Doe/Old Coat/preview.png"), b"\x89PNG\r\n\x1a\n").unwrap();
    let links = env.mods.join(crate::imm::LINKS);
    fs::create_dir_all(links.join("Ellen Joe")).unwrap();
    assert!(make_link(&store.join("Ellen Joe/Beach Day"), &links.join("Ellen Joe/Beach Day")));
    json(&root.join("Local/Integrated Mod Manager (IMM)/configZZ.json"), j!({
        "version": "4.0.0", "custom": 1, "sourceDir": own, "targetDir": env.mods, "game": "ZZ",
        "settings": {"launch": 0, "hotReload": 1, "onlineType": "Mod", "customCategories": {}},
        "data": {
            r"Ellen Joe\Beach Day": {"addedAt": 1790000000000u64, "source": "https://gamebanana.com/mods/123456", "updatedAt": 1790000000000u64, "installedAt": 1790000000000u64, "viewedAt": 1790000000000u64, "tags": ["fav"]},
            r"Jane Doe\Old Coat": {"note": "from a friend", "tags": ["nsfw"], "vars": {"mod.ini": {"coat": {"state": "2"}}}},
        },
        "presets": [{"name": "Daily", "data": [r"Ellen Joe\Beach Day", r"Jane Doe\Old Coat"], "hotkey": "alt+1"}],
        "updatedAt": "2026-12-22T00:00:00.000Z", "categories": [],
    }));
    let before = files(&own);
    let all = read_all(&env);
    assert!(all.iter().all(|s| s.id != "linked"), "it isn't an unknown manager");
    let sum = summary(find(&all, "imm"));
    assert_eq!((sum.inside, sum.outside, sum.presets), (1, 2, 1));
    let res = run(&db, &env, all.into_iter().find(|s| s.id == "imm").unwrap(), Mode::Copy).unwrap();
    assert_eq!(res.added.len(), 2, "{:?}", res.notes);
    let list = library::list(&db.lock().unwrap(), "zzz").unwrap();
    assert_eq!(list.len(), 3, "{:?}", list.iter().map(|e| &e.rel_path).collect::<Vec<_>>());
    let of = |n: &str| list.iter().find(|e| e.name == n).unwrap_or_else(|| panic!("{n}"));
    let (beach, coat) = (of("Beach Day"), of("Old Coat"));
    assert!(beach.enabled && beach.favorite && beach.source.as_ref().is_some_and(|s| s.mod_id == 123456) && beach.tags.is_empty(), "{beach:?}");
    assert!(!coat.enabled && coat.nsfw && coat.notes.as_deref() == Some("from a friend") && coat.preview.is_some(), "{coat:?}");
    assert_eq!(library::saved_vars(&db.lock().unwrap(), "zzz", &coat.id).unwrap().len(), 1, "the option it had last");
    assert_eq!(profile_mods(&db, "zzz", "Daily").len(), 2);
    undo(&db, &root.join("data"), &res.undo).unwrap();
    assert_eq!(library::list(&db.lock().unwrap(), "zzz").unwrap().len(), 1);
    assert!(files(&own) == before, "its own folder is as it was");
    fs::remove_dir_all(&root).unwrap();
}

/// No Reload Mod Manager 3.3.2 keeps mods the player took out in `DISABLED_MANAGED_REMOVED`: they stay off, and the move leaves them.
#[test]
fn nrmm_removed_mods_stay_off() {
    let root = temp("nrmmout");
    let (db, env) = setup("zzz", &root);
    mod_at(&env.mods.join("DISABLED_MANAGED_REMOVED/Old Coat"));
    mod_at(&env.mods.join("_MANAGED_/group_1/Beach Day"));
    fs::write(env.mods.join("_MANAGED_/group_1/groupname"), "Ellen Joe").unwrap();
    crate::nrmm::takeover(&db, "zzz").unwrap();
    library::scan(&db, "zzz").unwrap();
    let list = library::list(&db.lock().unwrap(), "zzz").unwrap();
    let old = list.iter().find(|e| e.name == "Old Coat").expect("it is still there");
    assert!(!old.enabled && old.character.is_none(), "{old:?}");
    assert!(env.mods.join("DISABLED_MANAGED_REMOVED/Old Coat/mod.ini").is_file());
    fs::remove_dir_all(&root).unwrap();
}

/// d3dxSkinManage 1.6.4: a loaded mod, one it unloaded, one only packed, one of its index that isn't on this PC, and a folder
/// somebody put into its Mods by hand (`_<name>`, which it never touches).
#[test]
fn d3dxsm_1_6() {
    let root = temp("d3dx16");
    let (db, env) = setup("zzz", &root);
    let home = root.join("Home/Desktop/d3dxSkinManage");
    let user = home.join("home/ZZZ");
    let sha = |n: u32| format!("{:040x}", 0xd3d0_0000u64 + u64::from(n));
    let item = |object: &str, name: &str, grading: &str| j!({"object": object, "type": "7z", "name": name, "explain": "", "grading": grading, "author": "somebody", "tags": ["day"]});
    json(&user.join("modsIndex/local.json"), j!({"information": {"name": "local"}, "mods": {
        sha(1): item("Ellen Joe", "Beach Day", "G"), sha(2): item("Jane Doe", "Old Coat", "X"), sha(3): item("Jane Doe", "Night Shift", "P"), sha(4): item("Anby", "Not here", "G"),
    }}));
    json(&user.join("configuration"), j!({".con_is_configuration": true, ".con_read_only": false, "GamePath": root.join("Games/ZenlessZoneZero.exe")}));
    fs::create_dir_all(user.join("work/Mods")).unwrap();
    fs::write(user.join("work/d3dx.ini"), "[Loader]\ntarget = ZenlessZoneZero.exe\n").unwrap();
    mod_at(&user.join("work/Mods").join(sha(1)));
    mod_at(&user.join("work/Mods").join(format!("disabled-{}", sha(2))));
    mod_at(&user.join("work/Mods/_Shared tools"));
    let packed = root.join("packed");
    mod_at(&packed);
    fs::create_dir_all(home.join("resources/mods")).unwrap();
    let mut z = zip::ZipWriter::new(fs::File::create(home.join("resources/mods").join(sha(3))).unwrap());
    z.start_file("mod.ini", zip::write::SimpleFileOptions::default()).unwrap();
    std::io::Write::write_all(&mut z, &fs::read(packed.join("mod.ini")).unwrap()).unwrap();
    z.finish().unwrap();
    let before = files(&home);
    let src = read_all(&env).into_iter().find(|s| s.id == "d3dxsm").unwrap();
    let res = run(&db, &env, src, Mode::Copy).unwrap();
    let list = library::list(&db.lock().unwrap(), "zzz").unwrap();
    let got: Vec<(&str, bool, bool)> = { let mut v: Vec<_> = list.iter().map(|e| (e.name.as_str(), e.enabled, e.nsfw)).collect(); v.sort(); v };
    assert_eq!(got, [("Beach Day", true, false), ("Night Shift", false, false), ("Old Coat", false, true), ("Shared tools", true, false)], "{:?}", res.notes);
    undo(&db, &root.join("data"), &res.undo).unwrap();
    assert!(files(&home) == before, "its own folder is as it was");
    fs::remove_dir_all(&root).unwrap();
}

/// GB Mod Manager 0.0.9: a mod it installed has its GameBanana id in `id` alone; and the shared folder an older version kept every
/// game's mods in, with links in Mods.
#[test]
fn gbmm_0_0_9() {
    let root = temp("gb009");
    let (db, env) = setup("zzz", &root);
    let shared = root.join("Roaming/GB Mod Manager/mods");
    let (day, coat, hat, other) = (env.mods.join("Beach Day_123456"), shared.join("Old Coat_77"), shared.join("Night Shift_78"), shared.join("Raiden Kimono_79"));
    for d in [&day, &coat, &hat, &other] { mod_at(d); }
    assert!(make_link(&coat, &env.mods.join("Old Coat_77")));
    assert!(make_link(&hat, &env.mods.join("Night Shift_78")) && remove_link(&env.mods.join("Night Shift_78")).is_ok());
    let item = |id: u64, name: &str, game: u64, at: &Path, on: bool| j!({
        "id": id, "name": name, "gameName": "", "gameId": game, "fileId": 1000 + id, "fileName": "a.zip", "downloadUrl": "https://gamebanana.com/dl/1", "installPath": at, "installedTimestamp": 1790000000000u64, "enabled": on,
    });
    json(&root.join("Home/.gb-mod-manager/store.json"), j!({"mods": {
        "123456": item(123456, "Beach Day", 19567, &day, false), "77": item(77, "Old Coat", 19567, &coat, true), "78": item(78, "Night Shift", 19567, &hat, false), "79": item(79, "Raiden Kimono", 8552, &other, true),
    }, "gamePaths": {"19567": env.mods}, "gameExePaths": {}}));
    let all = read_all(&env);
    assert!(all.iter().all(|s| s.id != "linked"), "its folder is known, so no other game's mods come from it");
    let res = run(&db, &env, all.into_iter().find(|s| s.id == "gbmm").unwrap(), Mode::Copy).unwrap();
    let list = library::list(&db.lock().unwrap(), "zzz").unwrap();
    let got: Vec<(&str, bool, Option<u64>)> = { let mut v: Vec<_> = list.iter().map(|e| (e.name.as_str(), e.enabled, e.source.as_ref().map(|s| s.mod_id))).collect(); v.sort(); v };
    assert_eq!(got, [("Beach Day", false, Some(123456)), ("Night Shift", false, Some(78)), ("Old Coat", true, Some(77))], "{:?}", res.notes);
    fs::remove_dir_all(&root).unwrap();
}

/// EMMM 2.0: a mod that moved since its collection was saved, an object that is off in one, two collections of one name, and the
/// draft it works on, which is no collection of the player's.
#[test]
fn emmm_2_0() {
    let root = temp("emmm20");
    let (db, env) = setup("zzz", &root);
    for m in ["Ellen Joe/Beach Day", "Jane Doe/DISABLED Old Coat", "Anby/Night Shift"] { mod_at(&env.mods.join(m)); }
    let file = root.join("Roaming/com.reynalivan.emmm/app.db");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let c = Connection::open(&file).unwrap();
    c.execute_batch("
        CREATE TABLE games (id TEXT PRIMARY KEY, game_type INTEGER NOT NULL, name TEXT NOT NULL, path TEXT NOT NULL, mods_path TEXT NOT NULL) STRICT;
        CREATE TABLE mods (id TEXT PRIMARY KEY, game_id TEXT NOT NULL, object_id TEXT, folder_path TEXT NOT NULL, folder_path_key TEXT NOT NULL, actual_name TEXT NOT NULL) STRICT;
        CREATE TABLE collections (id TEXT PRIMARY KEY, game_id TEXT NOT NULL, name TEXT NOT NULL, is_safe INTEGER NOT NULL) STRICT;
        CREATE TABLE collection_mods (collection_id TEXT NOT NULL, mod_id TEXT, mod_path TEXT NOT NULL, mod_path_key TEXT, object_ref_key TEXT NOT NULL) STRICT;
        CREATE TABLE collection_objects (collection_id TEXT NOT NULL, object_ref_key TEXT NOT NULL, is_enabled INTEGER NOT NULL DEFAULT 1) STRICT;
        CREATE TABLE collection_runtime_state (game_id TEXT PRIMARY KEY, draft_collection_id TEXT) STRICT;
        INSERT INTO mods VALUES ('m1', 'g', 'o1', 'Ellen Joe/Beach Day', 'ellen joe/beach day', 'Beach Day');
        INSERT INTO collections VALUES ('c1', 'g', 'Daily', 1), ('c2', 'g', 'Daily', 0), ('c3', 'g', 'Draft', 1);
        INSERT INTO collection_mods VALUES ('c1', 'm1', 'Ellen Joe/Named otherwise', NULL, 'ellen joe'), ('c1', NULL, 'Jane Doe/Old Coat', NULL, 'jane doe'), ('c1', NULL, 'Anby/Night Shift', NULL, 'anby'), ('c2', NULL, 'Anby/Night Shift', NULL, 'anby'), ('c3', NULL, 'Anby/Night Shift', NULL, 'anby');
        INSERT INTO collection_objects VALUES ('c1', 'anby', 0), ('c1', 'ellen joe', 1);
        INSERT INTO collection_runtime_state VALUES ('g', 'c3');").unwrap();
    c.execute("INSERT INTO games VALUES ('g', 1, 'ZZZ', 'x', ?1)", [env.mods.to_string_lossy()]).unwrap();
    drop(c);
    library::scan(&db, "zzz").unwrap();
    let res = run(&db, &env, read_all(&env).into_iter().find(|s| s.id == "emmm").unwrap(), Mode::Copy).unwrap();
    assert_eq!(res.profiles, ["Daily", "Daily (EMMM)"], "{:?}", res.notes);
    assert_eq!(profile_mods(&db, "zzz", "Daily"), ["Ellen Joe/Beach Day", "Jane Doe/DISABLED Old Coat"]);
    assert_eq!(profile_mods(&db, "zzz", "Daily (EMMM)"), ["Anby/Night Shift"]);
    fs::remove_dir_all(&root).unwrap();
}

/// GMM 3.0 knows whose mod it is when the folder doesn't say, and Nahida Desktop's older databases have no ids for games.
#[test]
fn gmm_characters_and_older_nahida() {
    let root = temp("gmm30");
    let (db, env) = setup("zzz", &root);
    for m in ["pack_01", "hud"] { mod_at(&env.mods.join(m)); }
    let file = root.join("Roaming/GenshinModManager/app_data_zzz.sqlite");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let c = Connection::open(&file).unwrap();
    c.execute_batch("
        CREATE TABLE settings (key TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL);
        CREATE TABLE entities (id INTEGER PRIMARY KEY AUTOINCREMENT, category_id INTEGER NOT NULL, name TEXT NOT NULL, slug TEXT UNIQUE NOT NULL);
        CREATE TABLE assets (id INTEGER PRIMARY KEY AUTOINCREMENT, entity_id INTEGER NOT NULL, name TEXT NOT NULL, description TEXT, folder_name TEXT NOT NULL UNIQUE, image_filename TEXT, author TEXT, category_tag TEXT);
        INSERT INTO entities (category_id, name, slug) VALUES (1, 'Ellen Joe', 'ellen-joe'), (1, 'Other/Unknown', 'characters-other');
        INSERT INTO assets (entity_id, name, folder_name) VALUES (1, 'Beach Day', 'pack_01'), (2, 'Clean HUD', 'hud');").unwrap();
    c.execute("INSERT INTO settings VALUES ('mods_folder_path', ?1)", [env.mods.to_string_lossy()]).unwrap();
    drop(c);
    let file = root.join("Home/.nahida-desktop/data.db");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let c = Connection::open(&file).unwrap();
    c.execute_batch("
        CREATE TABLE game_paths (game TEXT PRIMARY KEY NOT NULL, modFolderPath TEXT NOT NULL, linkedModFolderPath TEXT);
        CREATE TABLE mod_presets (id TEXT PRIMARY KEY NOT NULL, game_id TEXT NOT NULL, name TEXT NOT NULL);
        CREATE TABLE mod_preset_items (preset_id TEXT NOT NULL, relative_path TEXT NOT NULL, is_enabled INTEGER NOT NULL, item_order INTEGER NOT NULL);
        INSERT INTO mod_presets VALUES ('p', 'ZZZ', 'Daily');
        INSERT INTO mod_preset_items VALUES ('p', 'pack_01', 1, 0), ('p', 'hud', 0, 1);").unwrap();
    c.execute("INSERT INTO game_paths VALUES ('ZZZ', ?1, NULL)", [env.mods.to_string_lossy()]).unwrap();
    drop(c);
    library::scan(&db, "zzz").unwrap();
    let all = read_all(&env);
    for id in ["gmm", "nahida"] { run(&db, &env, read_all(&env).into_iter().find(|s| s.id == id).unwrap(), Mode::Copy).unwrap(); }
    assert_eq!(all.iter().filter(|s| s.id == "gmm" || s.id == "nahida").count(), 2);
    let list = library::list(&db.lock().unwrap(), "zzz").unwrap();
    let got: Vec<(&str, Option<&str>)> = { let mut v: Vec<_> = list.iter().map(|e| (e.name.as_str(), e.character.as_deref())).collect(); v.sort(); v };
    assert_eq!(got, [("Beach Day", Some("Ellen Joe")), ("Clean HUD", None)]);
    assert_eq!(profile_mods(&db, "zzz", "Daily"), ["pack_01"]);
    fs::remove_dir_all(&root).unwrap();
}

/// Peaky Mod Manager writes characters its own way ("ZhuYuan", "Seith", "Anby0"): each one of its list is somebody here, but for
/// the newest, whom gachamod learns of from GameBanana (Dracaene, Lindverne, Eldreda).
#[test]
fn peaky_names_are_known() {
    let m = crate::aliases::Matcher::new("zzz", &[]);
    let who = |n: &str| { let n = crate::managers::peaky_character(n); m.exact(&n).or_else(|| m.best(&[&n])) };
    let list = ["Belle", "Wise", "Anby", "Billy", "Nicole", "Nekomata", "Koleda", "Ben", "Grace", "Anton", "Lycaon", "Rina", "Corin", "Soldier11", "Soukaku", "Lucy", "Piper", "Ellen", "ZhuYuan", "Qingyi", "Jane", "Seith", "Caesar", "Burnice", "Yanagi", "Lighter", "Harumasa", "Miyabi", "Astra", "Evelyn", "Pulchra", "Anby0", "Trigger", "Hugo", "Vivian", "Yixuan", "PanYinhu", "JuFufu", "Yuzuha", "Alice", "Seed", "Orphie", "Lucia", "Manato", "Yidhari", "Dialyn", "Banyue", "Zhao", "YeShunguang", "Sunna", "Aria", "Nangong", "Cissia", "Promeia", "StarlightBilly", "Pyrois", "Velina", "Norma", "Remielle", "Sigrid", "Claret", "Roxy", "Phoenix", "Severian"];
    let missing: Vec<&str> = list.into_iter().filter(|n| who(n).is_none()).collect();
    assert!(missing.is_empty(), "{missing:?}");
    assert_ne!(who("Anby0"), who("Anby"));
    assert_eq!(who("Seith"), who("Seth"));
}

/// A manager whose mods are all in Mods and that has no presets still knows things: the player is offered those, once, and again
/// after an Undo.
#[test]
fn what_only_a_manager_knows_is_offered() {
    let root = temp("knows");
    let (db, env) = setup("zzz", &root);
    for m in ["pack_01", "hud"] { mod_at(&env.mods.join(m)); }
    let file = root.join("Roaming/GenshinModManager/app_data_zzz.sqlite");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let c = Connection::open(&file).unwrap();
    c.execute_batch("
        CREATE TABLE settings (key TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL);
        CREATE TABLE entities (id INTEGER PRIMARY KEY AUTOINCREMENT, category_id INTEGER NOT NULL, name TEXT NOT NULL, slug TEXT UNIQUE NOT NULL);
        CREATE TABLE assets (id INTEGER PRIMARY KEY AUTOINCREMENT, entity_id INTEGER NOT NULL, name TEXT NOT NULL, description TEXT, folder_name TEXT NOT NULL UNIQUE, image_filename TEXT, author TEXT, category_tag TEXT);
        INSERT INTO entities (category_id, name, slug) VALUES (1, 'Ellen Joe', 'ellen-joe'), (1, 'Other/Unknown', 'characters-other');
        INSERT INTO assets (entity_id, name, folder_name) VALUES (1, 'Beach Day', 'pack_01'), (2, 'hud', 'hud');").unwrap();
    c.execute("INSERT INTO settings VALUES ('mods_folder_path', ?1)", [env.mods.to_string_lossy()]).unwrap();
    drop(c);
    library::scan(&db, "zzz").unwrap();
    let gmm = || read_all(&env).into_iter().find(|s| s.id == "gmm").unwrap();
    let news = || count_details(&db.lock().unwrap(), &env, &gmm()).unwrap();
    assert_eq!(news(), 1, "it knows nothing new about the other one");
    let res = run(&db, &env, gmm(), Mode::Copy).unwrap();
    assert_eq!(res.notes, ["Brought in details for 1 mod from GMM"]);
    assert_eq!(news(), 0);
    // what the player empties afterwards isn't offered again
    let id = library::list(&db.lock().unwrap(), "zzz").unwrap().into_iter().find(|e| e.name == "Beach Day").unwrap().id;
    library::update_meta(&db.lock().unwrap(), "zzz", &id, &library::MetaPatch { name: Some("pack_01".into()), ..Default::default() }).unwrap();
    assert_eq!(news(), 0);
    undo(&db, &root.join("data"), &res.undo).unwrap();
    assert_eq!(news(), 1);
    fs::remove_dir_all(&root).unwrap();
}

/// Another version of a mod that is here, copied or moved in, says whose it is, and goes back under its own name.
#[test]
fn another_version_says_whose_it_is() {
    for mode in [Mode::Copy, Mode::Move] {
        let root = temp("versions");
        let (db, env) = setup("zzz", &root);
        let lib = root.join("Home/Peaky");
        mod_at(&env.mods.join("Maid"));
        // of nobody known, while the one that comes in is somebody's: the two are told apart without it
        mod_at(&env.mods.join("Swimsuit"));
        for m in ["Maid", "Old Coat", "Swimsuit"] { mod_at(&lib.join(m)); }
        fs::write(lib.join("Swimsuit/modinfo.json"), r#"{"name":"","title":"","modType":"Character","coverImage":"","character":"JaneDoe"}"#).unwrap();
        library::scan(&db, "zzz").unwrap();
        let mut src = Source::new("peaky", "Peaky Mod Manager", &[], &lib);
        src.outside = ["Maid", "Old Coat", "Swimsuit"].map(|n| Outside { dir: lib.join(n), rel: n.into(), on: true, ..Default::default() }).into();
        let res = run(&db, &env, src, mode).unwrap();
        let names = || { let mut v: Vec<String> = library::list(&db.lock().unwrap(), "zzz").unwrap().into_iter().map(|e| e.name).collect(); v.sort(); v };
        assert_eq!(names(), ["Maid", "Maid (Peaky Mod Manager)", "Old Coat", "Swimsuit", "Swimsuit"], "{mode:?} {:?}", res.notes);
        undo(&db, &root.join("data"), &res.undo).unwrap();
        assert_eq!(names(), ["Maid", "Swimsuit"], "{mode:?}");
        assert!(lib.join("Maid/mod.ini").is_file());
        assert!(library::read_sidecar(&lib.join("Maid")).is_none_or(|sc| sc.name == "Maid"), "{mode:?}");
        fs::remove_dir_all(&root).unwrap();
    }
}

/// The manager's copy of a mod that is here stays out, and what it knows about it comes over: also the second time, after an Undo.
#[test]
fn a_mod_that_is_here_learns_again_after_undo() {
    let root = temp("again");
    let (db, env) = setup("zzz", &root);
    let lib = root.join("Home/Peaky");
    mod_at(&env.mods.join("Maid"));
    copy_tree(&env.mods.join("Maid"), &lib.join("Maid")).unwrap();
    fs::write(lib.join("Maid/modinfo.json"), r#"{"name":"Maid","title":"Maid","modType":"Character","coverImage":"","character":"JaneDoe","source":"https://gamebanana.com/mods/42"}"#).unwrap();
    library::scan(&db, "zzz").unwrap();
    let page = || { let l = library::list(&db.lock().unwrap(), "zzz").unwrap(); assert_eq!(l.len(), 1); l[0].source.as_ref().map(|s| s.mod_id) };
    for time in 1..=2 {
        let mut all = [Source::new("peaky", "Peaky Mod Manager", &[], &lib)];
        all[0].outside = vec![Outside { dir: lib.join("Maid"), rel: "Maid".into(), on: true, ..Default::default() }];
        skip_done(&db.lock().unwrap(), "zzz", &mut all);
        let [src] = all;
        let res = run(&db, &env, src, Mode::Copy).unwrap();
        assert_eq!(page(), Some(42), "time {time}: {:?}", res.notes);
        undo(&db, &root.join("data"), &res.undo).unwrap();
        assert_eq!(page(), None);
    }
    fs::remove_dir_all(&root).unwrap();
}

/// A mod whose variants gachamod lists one by one is one folder in the manager's library: that one is here too.
#[test]
fn a_mod_with_variants_is_here_too() {
    let root = temp("variants");
    let (db, env) = setup("zzz", &root);
    let lib = root.join("Home/Peaky");
    for v in ["Day", "Night"] { mod_at(&env.mods.join("Office").join(v)); mod_at(&env.mods.join("Office Party").join(v)); }
    copy_tree(&env.mods.join("Office"), &lib.join("Office")).unwrap();
    fs::write(lib.join("Office/modinfo.json"), r#"{"name":"Office","title":"Office","modType":"Character","coverImage":"","character":"JaneDoe","source":"https://gamebanana.com/mods/42"}"#).unwrap();
    library::scan(&db, "zzz").unwrap();
    let before: Vec<String> = library::list(&db.lock().unwrap(), "zzz").unwrap().into_iter().map(|e| e.rel_path).collect();
    assert_eq!(before.len(), 4, "{before:?}");
    let mut src = Source::new("peaky", "Peaky Mod Manager", &[], &lib);
    src.outside = vec![Outside { dir: lib.join("Office"), rel: "Office".into(), on: true, ..Default::default() }];
    src.presets = vec![Preset { name: "Daily".into(), entries: vec![Entry { refs: vec![Ref::Path(lib.join("Office/Day"))], ..Default::default() }], ..Default::default() }];
    let res = run(&db, &env, src, Mode::Copy).unwrap();
    let list = library::list(&db.lock().unwrap(), "zzz").unwrap();
    assert_eq!(list.iter().map(|e| e.rel_path.clone()).collect::<Vec<_>>(), before, "{:?}", res.notes);
    assert_eq!(list.iter().filter(|e| e.source.as_ref().is_some_and(|s| s.mod_id == 42)).count(), 1);
    assert_eq!(profile_mods(&db, "zzz", "Daily"), ["Office/Day"]);
    fs::remove_dir_all(&root).unwrap();
}

/// Mod 管家 names a mod in its presets by the folder in its repository, also when that mod is here already, somewhere else.
#[test]
fn a_preset_finds_the_mod_that_was_here() {
    let root = temp("byplace");
    let (db, env) = setup("zzz", &root);
    let repo = root.join("XXMI/Mod Repository");
    for m in ["DISABLED_Hoodie", "Maid"] { mod_at(&env.mods.join(m)); }
    copy_tree(&env.mods.join("DISABLED_Hoodie"), &repo.join("Jane Doe/Hoodie")).unwrap();
    mod_at(&repo.join("Jane Doe/Old Coat"));
    let home = root.join("Home/.mod-manager");
    json(&home.join("config.json"), j!({"schema": 2, "games": {"zzmi": {"importer": "ZZMI", "mods_dir": env.mods, "libs_abs": [repo], "pinned_mods": ["Jane Doe/Hoodie"]}}}));
    json(&home.join("presets.json"), j!({"zzmi": {"Daily": {"enabled": ["Jane Doe/Hoodie", "Jane Doe/Old Coat"]}}}));
    library::scan(&db, "zzz").unwrap();
    let res = run(&db, &env, read_all(&env).into_iter().find(|s| s.id == "butler").unwrap(), Mode::Copy).unwrap();
    assert_eq!(profile_mods(&db, "zzz", "Daily"), ["DISABLED_Hoodie", "Jane Doe/DISABLED Old Coat"], "{:?}", res.notes);
    let list = library::list(&db.lock().unwrap(), "zzz").unwrap();
    assert_eq!(list.iter().filter(|e| e.favorite).map(|e| e.name.as_str()).collect::<Vec<_>>(), ["Hoodie"]);
    fs::remove_dir_all(&root).unwrap();
}

/// A mod that ran in the manager's own 3DMigoto comes in off when one that is on in Mods changes the same parts: both can't show.
#[test]
fn a_clash_from_another_loader_comes_in_off() {
    let root = temp("clash");
    let (db, env) = setup("zzz", &root);
    let lib = root.join("Home/d3dx/work/Mods");
    // the part they share, and one of its own: with the same lines they'd be the same mod
    let write = |dir: &Path, hash: &str, own: &str| { fs::create_dir_all(dir).unwrap(); fs::write(dir.join("mod.ini"), format!("[TextureOverrideBody]\nhash = {hash}\nib = null\n[TextureOverrideHead]\nhash = {own}\nib = null\n")).unwrap(); };
    write(&env.mods.join("Maid"), "1a2b3c4d", "00000001");
    write(&env.mods.join("DISABLED Coat"), "22222222", "00000002");
    for (m, hash, own) in [("Old Maid", "1a2b3c4d", "00000003"), ("Old Coat", "22222222", "00000004"), ("Hat", "33333333", "00000005")] { write(&lib.join(m), hash, own); }
    library::scan(&db, "zzz").unwrap();
    let mut src = Source::new("d3dxsm", "d3dxSkinManage", &[], &lib);
    src.outside = ["Old Maid", "Old Coat", "Hat"].map(|n| Outside { dir: lib.join(n), rel: n.into(), on: true, ..Default::default() }).into();
    let res = run(&db, &env, src, Mode::Copy).unwrap();
    let list = library::list(&db.lock().unwrap(), "zzz").unwrap();
    let mut got: Vec<(&str, bool)> = list.iter().map(|e| (e.name.as_str(), e.enabled)).collect();
    got.sort();
    assert_eq!(got, [("Coat", false), ("Hat", true), ("Maid", true), ("Old Coat", true), ("Old Maid", false)]);
    assert!(res.notes.iter().any(|n| n == "\"Old Maid\" came in off, since \"Maid\" is on and changes the same parts"), "{:?}", res.notes);
    fs::remove_dir_all(&root).unwrap();
}
