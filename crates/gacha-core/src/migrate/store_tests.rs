//! The managers of stores.rs, hestia.rs and readers.rs with files as their own code writes them: every key and stand-in is the
//! program's (the version is at each test, what was read of it in docs/managers.md), the mods in them are made up.

use super::tests::{json, mod_at, profile_mods, setup, temp};
use super::*;
use serde_json::json as j;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

fn bring(db: &Shared, env: &Env, id: &str) -> MigrateResult {
    let all = read_all(env);
    let names: Vec<String> = all.iter().map(|s| s.id.clone()).collect();
    run(db, env, all.into_iter().find(|s| s.id == id).unwrap_or_else(|| panic!("{id} not in {names:?}")), Mode::Copy).unwrap()
}

fn mods_of(db: &Shared, game: &str) -> Vec<ModEntry> { library::list(&db.lock().unwrap(), game).unwrap() }

fn named(db: &Shared, game: &str, name: &str) -> ModEntry {
    let list = mods_of(db, game);
    let mut found: Vec<ModEntry> = list.iter().filter(|e| e.name == name).cloned().collect();
    assert_eq!(found.len(), 1, "{name}: {:?}", list.iter().map(|e| (&e.name, &e.rel_path)).collect::<Vec<_>>());
    found.remove(0)
}

fn page(e: &ModEntry) -> Option<u64> { e.source.as_ref().map(|s| s.mod_id) }

fn put(p: &Path, b: &[u8]) { fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, b).unwrap(); }

/// Every file below a folder with its bytes, but gachamod's own.
fn state(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut v: Vec<_> = walkdir::WalkDir::new(dir).into_iter().flatten().filter(|e| e.file_type().is_file() && e.file_name() != crate::model::SIDECAR_FILE)
        .map(|e| (e.path().strip_prefix(dir).unwrap().to_string_lossy().into_owned(), fs::read(e.path()).unwrap())).collect();
    v.sort();
    v
}

/// WZMM 0.3.3: what it knows is in one list by folder names in small letters, a rename leaves the copy in the mod's folder as it
/// was, nobody's mod is "Other"'s, and `modvars` has every version it downloaded, one of them a copy of what is in Mods.
#[test]
fn wzmm_0_3_3() {
    let root = temp("wzmm033");
    let (db, env) = setup("zzz", &root);
    let zzmi = env.mods.parent().unwrap().to_path_buf();
    mod_at(&env.mods.join("Ellen Beach"));
    // renamed there: the file in the folder still has the first name
    json(&env.mods.join("Ellen Beach/modmeta.json"), j!({ "id": 5123, "name": "beach v1", "character": "Ellen Joe", "characterId": 30311, "category": "Character Skins", "author": "Petra", "sourceUrl": "https://gamebanana.com/mods/5123", "updatedAt": 1 }));
    mod_at(&env.mods.join("Menu"));
    mod_at(&zzmi.join("dismods/Jane Coat"));
    let kept = zzmi.join("modvars/Jane Coat");
    for v in ["coat_v1", "Original"] { fs::create_dir_all(kept.join(v)).unwrap(); fs::copy(zzmi.join("dismods/Jane Coat/mod.ini"), kept.join(v).join("mod.ini")).unwrap(); }
    mod_at(&kept.join("coat_v2"));
    put(&kept.join(".active_var"), b"Original");
    // two looks in one file, one of them picked
    let looks = zzmi.join("modvars/Miyabi Snow/snow_pack");
    for l in ["Red", "Blue"] { mod_at(&looks.join(l)); }
    fs::create_dir_all(env.mods.join("Miyabi Snow/Red")).unwrap();
    fs::copy(looks.join("Red/mod.ini"), env.mods.join("Miyabi Snow/Red/mod.ini")).unwrap();
    json(&zzmi.join("modvars/Miyabi Snow/.active_var"), j!({ "version": "snow_pack", "subVariations": ["Red"], "includeRoot": true }));
    // one version, all of it in Mods
    fs::create_dir_all(zzmi.join("modvars/Ellen Beach/beach")).unwrap();
    fs::copy(env.mods.join("Ellen Beach/mod.ini"), zzmi.join("modvars/Ellen Beach/beach/mod.ini")).unwrap();
    put(&zzmi.join("modvars/Ellen Beach/.active_var"), b"beach");
    let home = root.join("Roaming/wzmm");
    json(&home.join("settings.json"), j!({ "xxmiPath": format!("{}\\", zzmi.display()), "nsfwMode": "show", "language": "en", "favoriteAuthors": [], "usefulMods": [] }));
    json(&home.join("modmeta.json"), j!({
        "ellen beach": { "id": 5123, "name": "Ellen Beach", "character": "Ellen Joe", "characterId": 30311, "category": "Character Skins", "author": "Petra", "sourceUrl": "https://gamebanana.com/mods/5123", "description": "Two colours", "nsfw": true, "updatedAt": 2 },
        "jane coat": { "character": "Jane Doe", "characterLocalized": "Jane Doe", "characterId": 30312, "category": "Character Skins", "iconUrl": null, "updatedAt": 3 },
        "menu": { "character": "Other", "characterLocalized": "Other", "characterId": null, "category": "Other/Misc", "iconUrl": null, "updatedAt": 4 },
    }));
    json(&home.join("dowlinks.json"), j!({ "Jane Coat": "https://gamebanana.com/mods/77" }));
    json(&home.join("groups/group_1_a.json"), j!({ "id": "group_1_a", "name": "Old", "mods": ["Ellen Beach"], "createdAt": 1, "updatedAt": 5 }));
    json(&home.join("groups/group_2_b.json"), j!({ "id": "group_2_b", "name": "Squad", "mods": ["Ellen Beach", "Jane Coat"], "createdAt": 2, "updatedAt": 9 }));
    let before = (state(&zzmi.join("modvars")), state(&zzmi.join("dismods")), state(&home));

    let res = bring(&db, &env, "wzmm");
    assert_eq!(res.profiles, ["Squad", "Old"], "{:?}", res.notes);
    let beach = named(&db, "zzz", "Ellen Beach");
    assert_eq!((page(&beach), beach.nsfw, beach.notes.as_deref(), beach.character.as_deref(), beach.enabled), (Some(5123), true, Some("Two colours"), Some("Ellen Joe"), true));
    let coat = named(&db, "zzz", "Jane Coat");
    assert_eq!((page(&coat), coat.character.as_deref(), coat.enabled), (Some(77), Some("Jane Doe"), false));
    assert_eq!(named(&db, "zzz", "Menu").character, None, "Other is nobody");
    // the version that isn't in use, once, and the file with both looks
    assert!(!named(&db, "zzz", "Jane Coat (coat_v2)").enabled);
    let snow: Vec<ModEntry> = mods_of(&db, "zzz").into_iter().filter(|e| e.rel_path.contains("snow_pack")).collect();
    assert!(!snow.is_empty() && snow.iter().all(|e| !e.enabled), "{snow:?}");
    assert!(walkdir::WalkDir::new(&env.mods).into_iter().flatten().any(|e| e.path().ends_with("Blue/mod.ini")));
    assert!(!mods_of(&db, "zzz").iter().any(|e| e.rel_path.contains("Original") || e.rel_path.contains("coat_v1") || e.rel_path.contains("(beach)")));
    assert_eq!(profile_mods(&db, "zzz", "Squad"), ["DISABLED Jane Coat", "Ellen Beach"]);
    assert!((state(&zzmi.join("modvars")), state(&zzmi.join("dismods")), state(&home)) == before, "its files are as they were");
    fs::remove_dir_all(&root).unwrap();
}

/// GIMM 0.2.2: its file is in the folder with the inis, which can be one below the mod's, and that folder is what it copies
/// into Mods. The first file is its own template, comments and all.
#[test]
fn gimm_0_2_2() {
    let root = temp("gimm022");
    let (db, env) = setup("gi", &root);
    let lib = root.join("Collection");
    mod_at(&lib.join("raiden_download_1/RaidenShogunMod"));
    put(&lib.join("raiden_download_1/readme.txt"), b"thanks");
    put(&lib.join("raiden_download_1/RaidenShogunMod/GIMM.jsonc"), b"{\r\n// The structure of this file might change later.\r\n       \"character\":\"Raiden Shogun\",\r\n           \"name\" : \"Summer Kimono\",\r\n         \"author\" : \"knifoon\",\r\n        \"version\" : \"1\",\r\n    \"collection\"  : \"My Series\",\r\n         \"locked\" : false\r\n}");
    put(&lib.join("raiden_download_1/RaidenShogunMod/preview.png"), PNG);
    copy_tree(&lib.join("raiden_download_1/RaidenShogunMod"), &env.mods.join("RaidenShogunMod")).unwrap();
    mod_at(&lib.join("ghost/HuTaoMod"));
    json(&lib.join("ghost/HuTaoMod/GIMM.jsonc"), j!({ "name": "Ghost", "character": "Hu Tao", "locked": false }));
    json(&root.join("Roaming/gimm/config.json"), j!({ "general": { "Show Author": true }, "overrides": { "raidenshogun": "Raiden Shogun" }, "modFolder": lib, "gimiFolder": env.mods }));
    let res = bring(&db, &env, "gimm");
    assert_eq!(mods_of(&db, "gi").len(), 2, "the one that is on isn't there twice: {:?}", res.notes);
    let kimono = named(&db, "gi", "Summer Kimono");
    assert_eq!((kimono.enabled, kimono.character.as_deref(), kimono.preview.is_some()), (true, Some("Raiden Shogun"), true));
    let ghost = named(&db, "gi", "Ghost");
    assert_eq!((ghost.enabled, ghost.character.as_deref()), (false, Some("Hu Tao")));
    fs::remove_dir_all(&root).unwrap();
}

/// The tables of HoyoModManagerGo (its schema.sql).
const HOYO: &str = "
    CREATE TABLE mod(id INTEGER PRIMARY KEY NOT NULL, fname TEXT NOT NULL, game INTEGER NOT NULL, char_name TEXT NOT NULL, char_id INTEGER NOT NULL, selected BOOLEAN NOT NULL DEFAULT FALSE,
        preview_images TEXT NOT NULL DEFAULT '', gb_id INTEGER, mod_link TEXT, gb_file_name TEXT, gb_download_link TEXT, UNIQUE(fname, char_id, char_name));
    CREATE TABLE playlist(id INTEGER PRIMARY KEY NOT NULL, playlist_name TEXT NOT NULL DEFAULT '', game INTEGER NOT NULL);
    CREATE TABLE playlist_mod_cross_ref(playlist_id INTEGER NOT NULL, mod_id INTEGER NOT NULL, PRIMARY KEY (playlist_id, mod_id));
    CREATE TABLE tag(mod_id INTEGER NOT NULL, tag_name TEXT NOT NULL DEFAULT '', PRIMARY KEY(mod_id, tag_name));";

fn zip_of(p: &Path, files: &[(&str, &[u8])]) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    let mut z = zip::ZipWriter::new(fs::File::create(p).unwrap());
    for (n, b) in files { z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap(); std::io::Write::write_all(&mut z, b).unwrap(); }
    z.finish().unwrap();
}

/// HoyoModManagerGo as of 2026-11: nothing says where its store is until the player moves it, a mod is a zip in its folder beside
/// whole copies of its inis (`keymaps`), and one can be picked before it is made into a copy in Mods.
#[test]
fn hoyomm_packs_its_mods() {
    for moved in [false, true] {
        let root = temp("hoyo26");
        let (db, env) = setup("zzz", &root);
        let cache = root.join("Local/HoyoModManagerGo/cache");
        let store = if moved { root.join("Other drive/Mod store") } else { cache.join("mods") };
        let maid = store.join("ZZZ/Ellen/maid_v2");
        zip_of(&maid.join("maid.zip"), &[("maid.ini", b"[TextureOverrideMaid]\nhash = 0a0b0c0d\n"), ("Body.dds", b"dds")]);
        put(&maid.join("keymaps/maid_2026-11-01_10-00-00.ini"), b"[TextureOverrideMaid]\nhash = 0a0b0c0d\n");
        put(&maid.join("config/saved_conf.ini"), b"$swapvar = 1\n");
        // with space saving off a mod is a folder
        mod_at(&store.join("ZZZ/Ellen/gym/Gym files"));
        zip_of(&store.join("ZZZ/Jane/coat/coat.zip"), &[("coat.ini", b"[TextureOverrideCoat]\nhash = 11112222\n")]);
        mod_at(&env.mods.join("3_coat"));
        mod_at(&store.join("Genshin/Hu Tao/ghost/ghost"));
        fs::create_dir_all(cache.join("rosedb_basic")).unwrap();
        let long = "x".repeat(40_000);
        let mut kept = vec![("darktheme", Some("dark")), ("root_mod_dir", Some("D:\\an older place")), ("ignoredirs", Some(long.as_str()))];
        let place = store.to_string_lossy().into_owned();
        kept.push(("root_mod_dir", if moved { Some(place.as_str()) } else { None }));
        kept.push(("zzzdir", Some("C:\\elsewhere")));
        fs::write(cache.join("rosedb_basic/000000001.SEG"), crate::fixtures::rosedb(&kept)).unwrap();
        let c = Connection::open(cache.join("hmm.db")).unwrap();
        c.execute_batch(&format!("{HOYO}
            INSERT INTO mod (id, fname, game, char_name, char_id, selected, gb_id, mod_link) VALUES (1, 'maid_v2', 3, 'Ellen', 5, 0, 99, 'https://gamebanana.com/dl/1'), (2, 'gym', 3, 'Ellen', 5, 1, NULL, NULL), (3, 'coat', 3, 'Jane', 6, 1, NULL, NULL), (4, 'ghost', 1, 'Hu Tao', 7, 1, NULL, NULL);
            INSERT INTO tag VALUES (1, 'favourite dress'), (1, 'blue');
            INSERT INTO playlist VALUES (1, 'Night', 3), (2, 'Other game', 1);
            INSERT INTO playlist_mod_cross_ref VALUES (1, 1), (1, 3), (2, 4);")).unwrap();
        drop(c);
        let before = state(&store);
        let res = bring(&db, &env, "hoyomm");
        let maid = named(&db, "zzz", "maid_v2");
        assert_eq!((maid.enabled, page(&maid), maid.tags.clone(), maid.character.as_deref()), (false, Some(99), vec!["blue".to_string(), "favourite dress".into()], Some("Ellen Joe")), "{:?}", res.notes);
        assert!(Path::new(&maid.path).join("maid.ini").is_file() && !Path::new(&maid.path).join("keymaps").exists(), "the mod, not what the manager keeps beside it");
        assert!(named(&db, "zzz", "gym").enabled, "picked there");
        assert!(named(&db, "zzz", "coat").enabled);
        assert_eq!(mods_of(&db, "zzz").len(), 3);
        assert_eq!(res.profiles, ["Night"]);
        assert_eq!(profile_mods(&db, "zzz", "Night").len(), 2);
        assert!(state(&store) == before);
        fs::remove_dir_all(&root).unwrap();
    }
}

/// ZZZ Mod Hub (Fairy's Secret Folder) 2.4.0: the backup its Settings page saves is found where the window put it, when it is about
/// these mods, and a mod that is off is "DISABLED <name>".
#[test]
fn fairy_2_4() {
    let root = temp("fairy24");
    let (db, mut env) = setup("zzz", &root);
    env.search.push(root.join("Home/Downloads"));
    let tab = env.mods.join("Playable Characters/Ellen Joe - Default");
    json(&tab.join("category.json"), j!({ "character_id": "ellen_joe", "skin_id": "ellen_joe_default" }));
    mod_at(&tab.join("Maid"));
    json(&tab.join("Maid/.zmm-meta.json"), j!({ "gb_mod_id": 42, "downloaded_at": "1790000000", "source_url": "https://gamebanana.com/mods/42", "gb_last_updated": 1789000000, "author": "Petra", "original_file_name": "maid.zip", "notes": "short", "tags": ["dress"] }));
    mod_at(&tab.join("DISABLED Gym"));
    let profiles = j!([{ "id": "profile_1", "name": "Both", "description": "For photos", "createdAt": 1, "updatedAt": 2, "tab": "playable_characters", "enabledModRelativePaths": ["Ellen Joe - Default/Maid", "Ellen Joe - Default/Gym"] }]).to_string();
    let backup = |mods: &Path| j!({ "schemaVersion": 1, "exportedAt": "2026-12-20T10:00:00.000Z", "keys": { "mods_path": mods, "language": "en", "uiScale": "100", "favoriteMods": "[\"Gym\"]", "mod_profiles": profiles, "app_schema_version": "1" } });
    json(&root.join("Home/Downloads/zzz_mod_hub_backup_2026-12-20.json"), backup(&root.join("Another ZZMI/Mods")));
    assert!(!read_all(&env).iter().any(|s| s.id == "fairy"), "that one is about other mods");
    json(&root.join("Home/Downloads/zzz_mod_hub_backup_2026-12-20.json"), backup(&env.mods));
    let res = bring(&db, &env, "fairy");
    assert_eq!(res.profiles, ["Both"], "{:?}", res.notes);
    assert_eq!(profile_mods(&db, "zzz", "Both").len(), 2);
    let about = { let d = db.lock().unwrap(); profiles::list(&d, "zzz").unwrap().into_iter().find(|p| p.name == "Both").unwrap().description };
    assert_eq!(about.as_deref(), Some("For photos"));
    let (maid, gym) = (named(&db, "zzz", "Maid"), named(&db, "zzz", "Gym"));
    assert_eq!((page(&maid), maid.character.as_deref(), maid.notes.as_deref(), maid.tags.clone()), (Some(42), Some("Ellen Joe"), Some("short"), vec!["dress".to_string()]));
    assert_eq!((gym.enabled, gym.favorite, gym.character.as_deref()), (false, true, Some("Ellen Joe")));
    fs::remove_dir_all(&root).unwrap();
}

fn b64(parts: &[&str]) -> String { use base64::Engine; parts.iter().map(|p| base64::engine::general_purpose::STANDARD.encode(p)).collect::<Vec<_>>().join("\t") }

/// uyujkk's Integrated Mod Manager 5.0.0: `beta-shell.json` and `config.ini` beside its program. One mod is on as a link, one as a
/// copy on its list, one is off, and a folder in Mods that only has a mod's name isn't its copy.
#[test]
fn uyujkk_5_0() {
    let root = temp("uyujkk5");
    let (db, env) = setup("zzz", &root);
    let lib = root.join("Library");
    for m in ["Ellen Joe/Beach", "Ellen Joe/Maid", "Jane/Coat", "Jane/Gym"] { mod_at(&lib.join(m)); }
    fs::create_dir_all(lib.join("Jane/.imm-deleting-1")).unwrap();
    put(&lib.join("Jane/Coat/preview.png"), PNG);
    put(&lib.join("Jane/Coat/night shot.png"), b"\x89PNG\r\n\x1a\nnight");
    if !make_link(&lib.join("Ellen Joe/Beach"), &env.mods.join("Beach")) { fs::remove_dir_all(&root).unwrap(); return; }
    copy_tree(&lib.join("Jane/Coat"), &env.mods.join("Coat")).unwrap();
    // changed since, so it isn't alike any more
    put(&env.mods.join("Coat/mod.ini"), b"[TextureOverrideCoat]\nhash = 99998888\n$fixed = 1\n");
    mod_at(&env.mods.join("Gym"));
    let home = root.join("Home/Desktop/IMM/WinUI3");
    let value = |v: &str| j!({ "RelativeIniPath": "mod.ini", "Variable": "$swapvar", "RuntimeKey": "$\\mods\\maid\\mod.ini\\swapvar", "Value": v });
    let slot = |name: &str, at: Value, v: &str| j!({ "Id": name, "RepositoryId": "r1", "ModRelativePath": "Ellen Joe\\Maid", "Name": name, "SavedAtUtc": "2026-12-01T00:00:00+00:00", "ActivatedAtUtc": at, "IsModDefault": false, "Values": [value(v)], "PreviewFile": null });
    let profile = |repo: &str, name: &str, who: Value, mods: Value, states: Value| j!({ "Id": name, "RepositoryId": repo, "Name": name, "Character": who, "ModRelativePaths": mods, "IncludesPersistentState": true, "PersistentStates": states, "UpdatedAtUtc": "2026-12-01T00:00:00+00:00", "PreviewFile": null });
    json(&home.join("beta-shell.json"), j!({
        "ThemePreference": "light", "SelectedRepositoryId": "r1", "RepositoryGamesExplicit": true,
        "Repositories": [
            { "Id": "r0", "Name": "Genshin", "SourcePath": root.join("Genshin"), "TargetPath": root.join("GIMI/Mods"), "UseDirectoryLinks": false },
            { "Id": "r1", "Name": "ZZZ", "SourcePath": lib, "TargetPath": env.mods, "UseDirectoryLinks": true, "OnlineSourceSite": "GameBanana", "CharacterAvatarBindings": { "Jane": "Jane Doe" } },
        ],
        "CopyDeployments": [{ "RepositoryId": "r1", "SourceRelativePath": "Jane\\Coat", "DeployedPath": env.mods.join("Coat"), "RecordedAtUtc": "2026-12-01T00:00:00+00:00", "Origin": "copied" }],
        "OverlayFavoriteMods": [{ "RepositoryId": "r1", "RelativePath": "Ellen Joe/Maid" }],
        "LocalLibraries": { serde_json::to_string(&["r1", &lib.to_string_lossy().to_uppercase()]).unwrap(): { "ModTags": { "Jane/Coat": ["winter", "long"] }, "ModPreviewFiles": { "Jane/Coat": "night shot.png" }, "Filters": [] } },
        "ConfigurationProfiles": [
            profile("r1", "Daily", Value::Null, j!(["Ellen Joe\\Maid", "Jane\\Coat"]), j!([{ "ModRelativePath": "Ellen Joe\\Maid", "Values": [value("2")] }])),
            profile("r0", "Genshin one", Value::Null, j!(["Hu Tao\\Ghost"]), j!([])),
        ],
        "CharacterOutfits": [profile("r1", "Photo", j!("Jane"), j!(["Jane\\Gym"]), j!([]))],
        "ModPersistentSlots": [slot("Everyday", j!("2026-12-02T00:00:00+00:00"), "1"), slot("Party", j!("2026-12-05T00:00:00+00:00"), "3"), slot("Never on", Value::Null, "0")],
    }));
    let at = |m: &str| lib.join(m).to_string_lossy().into_owned();
    put(&home.join("config.ini"), format!("source_dir={}\r\ntarget_dir={}\r\nlauncher_path=\r\ntheme={}\r\nlanguage={}\r\nbinding={}\r\nmod_link={}\r\nmod_link={}\r\nmod_origin={}\r\n",
        b64(&[&lib.to_string_lossy()]), b64(&[&env.mods.to_string_lossy()]), b64(&["light"]), b64(&["en"]), b64(&[&at("Ellen Joe\\Maid"), "K", "hat"]),
        b64(&[&at("Ellen Joe\\Maid"), "https://gamebanana.com/mods/42"]), b64(&[&at("Jane\\Gym"), "https://example.com/gym"]),
        b64(&[&at("Jane\\Coat"), "GameBanana", "77", "Long Coat", "https://gamebanana.com/mods/77", "https://images.gamebanana.com/x.jpg", "2026-11-01T00:00:00.0000000+00:00", "9", "coat.zip"])).as_bytes());
    let before = (state(&lib), state(&home));

    assert!(!read_all(&env).iter().any(|s| s.id == "linked"), "it isn't an unknown manager");
    let res = bring(&db, &env, "uyujkk");
    let gym_there = mods_of(&db, "zzz").iter().filter(|e| e.folder.contains("Gym")).count();
    assert_eq!((mods_of(&db, "zzz").len(), gym_there), (5, 2), "{:?}", res.notes);
    let maid = named(&db, "zzz", "Maid");
    assert_eq!((page(&maid), maid.enabled, maid.favorite, maid.character.as_deref()), (Some(42), false, true, Some("Ellen Joe")));
    assert_eq!(library::saved_vars(&db.lock().unwrap(), "zzz", &maid.id).unwrap().iter().map(|v| (v.var.as_str(), v.value.as_str())).collect::<Vec<_>>(), [("swapvar", "3")], "the slot put on last");
    let coat = named(&db, "zzz", "Coat");
    assert_eq!((page(&coat), coat.enabled, coat.tags.clone(), coat.character.as_deref()), (Some(77), true, vec!["winter".to_string(), "long".into()], Some("Jane Doe")));
    assert_eq!(fs::read(coat.preview.as_ref().unwrap()).unwrap(), b"\x89PNG\r\n\x1a\nnight", "the picture the player picked");
    let theirs = mods_of(&db, "zzz").into_iter().find(|e| e.rel_path.starts_with("Jane/")).unwrap();
    assert_eq!((theirs.enabled, theirs.notes.as_deref(), theirs.character.as_deref()), (false, Some("Link: https://example.com/gym"), Some("Jane Doe")));
    assert_eq!(res.profiles, ["Daily", "Jane: Photo"]);
    assert_eq!(profile_mods(&db, "zzz", "Daily"), ["Coat", "Ellen Joe/DISABLED Maid"]);
    assert_eq!(profile_mods(&db, "zzz", "Jane: Photo"), ["Beach", "Jane/DISABLED Gym"], "Ellen's stays as it is on");
    assert!((state(&lib), state(&home)) == before);
    undo(&db, &root.join("data"), &res.undo).unwrap();
    assert_eq!(fs::read(env.mods.join("Coat/preview.png")).unwrap(), PNG);
    fs::remove_dir_all(&root).unwrap();

    // before repositories there was one, in config.ini
    let root = temp("uyujkk3");
    let (db, env) = setup("zzz", &root);
    let lib = root.join("Library");
    mod_at(&lib.join("Ellen Joe/Maid"));
    put(&root.join("Home/Desktop/ModFolderCopier/config.ini"), format!("source_dir={}\ntarget_dir={}\nmod_link={}\n", b64(&[&lib.to_string_lossy()]), b64(&[&env.mods.to_string_lossy()]), b64(&[&lib.join("Ellen Joe/Maid").to_string_lossy(), "https://gamebanana.com/mods/42"])).as_bytes());
    bring(&db, &env, "uyujkk");
    assert_eq!(page(&named(&db, "zzz", "Maid")), Some(42));
    fs::remove_dir_all(&root).unwrap();
}

/// Hestia's details of a mod, as it saves them.
fn hestia_mod(dir: &Path, id: &str, title: &str, gb: u64, on: bool) {
    mod_at(&if on { dir.to_path_buf() } else { dir.join(hestia::BOX) });
    put(&dir.join("\u{2B22}HESTIA/gb_1_1.jpg"), format!("picture of {title}").as_bytes());
    json(&dir.join("\u{2B22}HESTIA/metadata.json"), j!({
        "id": id, "metadata": { "extracted": { "description": null, "hotkeys": [], "discovered_executables": [], "readme_path": null, "text_sources": [], "requires_rabbitfx": false },
            "user": { "title": title, "description": null, "hotkeys": [], "notes": "", "folder_path": "", "cover_image": "\u{2B22}HESTIA/gb_1_1.jpg", "screenshots": ["\u{2B22}HESTIA/gb_1_1.jpg"], "category": "Perlica", "category_id": "c1" }, "prompt_for_missing_metadata": false },
        "source": { "gamebanana": { "mod_id": gb, "url": format!("https://gamebanana.com/mods/{gb}") }, "snapshot": { "title": title, "authors": ["Petra"], "version": "1.0", "publish_ts": 1, "update_ts": 2, "description": null, "preview_urls": [], "files": [] } },
        "unsafe_content": false, "unsafe_content_auto": false, "unsafe_content_preference": "Auto", "created_at": "2026-11-13T10:00:00Z", "updated_at": "2026-11-13T10:00:00Z",
    }));
}

/// Hestia 1.10.2: mods put away beside Mods, a mod that is off with its picture a folder up, and a profile that isn't on, as a
/// folder and packed. What is in Mods already doesn't come twice, and the profile that is on becomes one too.
#[test]
fn hestia_1_10() {
    for packed in [false, true] {
        let root = temp("hestia110");
        let (db, env) = setup("ef", &root);
        let beside = env.mods.parent().unwrap().to_path_buf();
        hestia_mod(&env.mods.join("Perlica/Dress"), "a", "Dress", 11, true);
        hestia_mod(&env.mods.join("Perlica/Coat"), "b", "Coat", 12, false);
        hestia_mod(&beside.join("Mods_Archived/Perlica/Old Hat"), "c", "Old Hat", 13, false);
        // the other profile: the same dress, off, and one of its own
        let other = if packed { root.join("made/One [1fe9ec7a]") } else { beside.join("Mods_Profiles/One [1fe9ec7a]") };
        copy_tree(&env.mods.join("Perlica/Dress/\u{2B22}HESTIA"), &other.join("Mods/Perlica/Dress/\u{2B22}HESTIA")).unwrap();
        put(&other.join("Mods/Perlica/Dress/DISABLED_BY_HESTIA/mod.ini"), &fs::read(env.mods.join("Perlica/Dress/mod.ini")).unwrap());
        hestia_mod(&other.join("Mods/Perlica/Swim"), "d", "Swim", 14, true);
        hestia_mod(&other.join("Mods_Archived/Perlica/Gym"), "e", "Gym", 15, true);
        let about = j!({ "format_version": 1, "profile_id": "1fe9ec7a", "game_id": "endfield", "display_name": "One: summer", "backend": "Xxmi", "created_at": "2026-11-13T10:00:00Z", "uncompressed_size": 4096, "file_count": 9, "portable_metadata": {}, "categories": null, "tools": null, "tool_blacklist": null, "source_fingerprint": null });
        json(&other.join("profile.json"), about);
        if packed {
            let file = beside.join("Mods_Profiles/One_ summer [1fe9ec7a].tzst");
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            let mut t = tar::Builder::new(zstd::stream::write::Encoder::new(fs::File::create(&file).unwrap(), 1).unwrap());
            t.append_path_with_name(other.join("profile.json"), "profile.json").unwrap();
            for d in ["Mods", "Mods_Archived"] { t.append_dir_all(d, other.join(d)).unwrap(); }
            t.into_inner().unwrap().finish().unwrap();
        }
        put(&beside.join("Mods_Profiles/readme.txt"), b"This folder stores inactive Hestia profiles");
        put(&root.join("Roaming/Hestia/hestia.toml"), b"version = 7\napp_version = \"1.10.2\"\nlanguage = \"English\"\ninterface_zoom = 1.0\n\n[[games]]\nenabled = true\n\n[profiles_by_game.endfield]\nactive_profile_id = \"7a15244d\"\n\n[[profiles_by_game.endfield.profiles]]\nid = \"7a15244d\"\ndisplay_name = \"Main\"\n\n[profiles_by_game.endfield.profiles.portable_metadata]\n\n[[profiles_by_game.endfield.profiles]]\nid = \"1fe9ec7a\"\ndisplay_name = \"One: summer\"\n");
        library::scan(&db, "ef").unwrap();
        let (before, was) = (state(&beside), mods_of(&db, "ef").len());

        let mut src = read_all(&env).into_iter().find(|s| s.id == "hestia").unwrap();
        let shown = summary(&src);
        assert_eq!((shown.inside, shown.outside, shown.presets), (2, if packed { 1 } else { 3 }, 2), "{:?}", shown.notes);
        assert!(!packed || shown.outside_bytes > 4096);
        let (made, notes) = hestia::open_packed(&env, &mut src);
        let res = run(&db, &env, src, Mode::Copy).unwrap();
        for d in made { fs::remove_dir_all(d).unwrap(); }
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(res.profiles, ["Main", "One: summer"], "{:?}", res.notes);
        assert_eq!(mods_of(&db, "ef").len(), 5);
        for (name, gb) in [("Old Hat", 13), ("Swim", 14), ("Gym", 15)] {
            let e = named(&db, "ef", name);
            assert_eq!((e.enabled, page(&e), e.character.as_deref(), e.preview.is_some()), (false, Some(gb), Some("Perlica"), true), "{name}");
            assert!(Path::new(&e.path).join("mod.ini").is_file(), "out of Hestia's box: {}", e.path);
        }
        assert!(named(&db, "ef", "Coat").preview.is_some(), "off, with its picture");
        assert_eq!(profile_mods(&db, "ef", "Main"), ["Perlica/Dress"]);
        assert_eq!(profile_mods(&db, "ef", "One: summer"), ["Perlica/DISABLED Swim"], "the dress is off in that one");
        undo(&db, &root.join("data"), &res.undo).unwrap();
        assert_eq!(mods_of(&db, "ef").len(), was);
        assert!(state(&beside) == before, "Hestia's folders are as they were");
        fs::remove_dir_all(&root).unwrap();
    }
}

/// The tables of d3dxSkinManage-Plus this needs (its library_schema.py, without the checks its own functions make).
const PLUS: &str = "
    CREATE TABLE nodes (id TEXT PRIMARY KEY, name TEXT NOT NULL DEFAULT '', name_en TEXT NOT NULL DEFAULT '', game_id TEXT NOT NULL, parent_id TEXT REFERENCES nodes(id), directory_name TEXT NOT NULL, thumbnail TEXT NOT NULL DEFAULT '', sort_order INTEGER NOT NULL DEFAULT 0, node_type TEXT NOT NULL DEFAULT 'category');
    CREATE TABLE mods (mod_id TEXT PRIMARY KEY, game_id TEXT NOT NULL, node_id TEXT REFERENCES nodes(id), name TEXT NOT NULL DEFAULT '', folder_name TEXT NOT NULL, path TEXT NOT NULL, content_hash TEXT NOT NULL DEFAULT '', info_json TEXT NOT NULL DEFAULT '{}', preview_images_json TEXT NOT NULL DEFAULT '[]', imported_at TEXT NOT NULL);
    CREATE TABLE deployment_records (mod_id TEXT PRIMARY KEY REFERENCES mods(mod_id), state TEXT NOT NULL, actual_path TEXT NOT NULL DEFAULT '');";

/// d3dxSkinManage-Plus 1.1.2: a mod it unpacked in Mods has only an id, one it turned off there "DISABLED_<id>_" in front of its
/// name, and the rest are packed in their containers with the inis the player changed beside them.
#[test]
fn d3dxplus_1_1_2() {
    let root = temp("plus112");
    let (db, env) = setup("zzz", &root);
    let app = root.join("Home/Desktop/d3dxSkinManage-Plus");
    let store = app.join("data/zzz_res");
    let ids = ["11111111111141118111111111111111", "22222222222242228222222222222222", "33333333333343338333333333333333"];
    let boxes = [store.join("mods/Agents/Ellen/Beach Day"), store.join("mods/Agents/Ellen/Maid"), store.join("mods/Coat")];
    for ((id, b), body) in ids.iter().zip(&boxes).zip(["Beach Day.7z", "Maid.zip", "Coat"]) {
        json(&b.join(".d3dxmod"), j!({ "schema": 1, "kind": "d3dxSkinManage-Plus.mod-container", "body": body, "body_type": if body.contains('.') { "archive" } else { "folder" }, "content_hash": "0".repeat(40), "mod_id": id, "imported_at": "2026-11-01T10:00:00" }));
        json(&b.join(".d3dxmeta/info.json"), j!({ "schema": 2, "kind": "d3dxSkinManage-Plus.mod-share", "name": "x", "info": {}, "previews": [], "local": {} }));
    }
    put(&boxes[0].join("Beach Day.7z"), b"not looked at while it is unpacked in Mods");
    zip_of(&boxes[1].join("Maid.zip"), &[("Maid v2/mod.ini", b"[KeySwap]\nkey = VK_UP\n[TextureOverrideMaid]\nhash = 0a0b0c0d\n"), ("Maid v2/Body.dds", b"dds")]);
    put(&boxes[1].join(".d3dxmeta/ini_overrides/mod.ini"), b"[KeySwap]\nkey = VK_F9\n[TextureOverrideMaid]\nhash = 0a0b0c0d\n");
    put(&boxes[1].join(".d3dxmeta/ini_overrides/.seeded"), b"");
    put(&boxes[1].join(".d3dxmeta/previews/own.png"), PNG);
    json(&boxes[1].join(".d3dxmeta/variants/look1.json"), j!({ "kind": "d3dx-mod-variant", "variant_id": "look1", "name": "Hat", "created_at": "", "updated_at": "", "source_content_hash": "", "declaration_fingerprint": "", "variables": [{ "ini_path": "mod.ini", "variable": "swapvar", "namespace_mode": "implicit", "value": "2" }] }));
    mod_at(&boxes[2].join("Coat"));
    put(&store.join("preview_cache").join(ids[0]).join("1.png"), PNG);
    let marker = |d: &Path, id: &str| { mod_at(d); json(&d.join(".d3dxmod"), j!({ "kind": "d3dxSkinManage-Plus.deployment", "mod_id": id, "content_hash": "0".repeat(40) })); };
    marker(&env.mods.join("Beach Day"), ids[0]);
    marker(&env.mods.join(format!("DISABLED_{}_Coat", &ids[2][..12])), ids[2]);
    json(&app.join("config/games.json"), j!({ "schema_version": 1, "games": [{ "id": "zzz-1", "name": "绝区零", "name_en": "Zenless Zone Zero", "mods_path": env.mods, "resource_dir": "zzz_res", "migoto_path": "", "exe_path": "", "preview": "" }], "last_game_id": "zzz-1", "current_presets": { "zzz-1": "default_zzz-1" }, "gamebanana_overrides": {} }));
    let c = Connection::open(app.join("data/mod_index.db")).unwrap();
    c.execute_batch(PLUS).unwrap();
    c.execute_batch("INSERT INTO nodes (id, name, name_en, game_id, parent_id, directory_name, node_type) VALUES ('n1', '代理人', 'Agents', 'zzz-1', NULL, 'Agents', 'category'), ('n2', '艾莲', 'Ellen Joe', 'zzz-1', 'n1', 'Ellen', 'character')").unwrap();
    let info = |v: Value| v.to_string();
    let gb = j!({ "mod_id": 512, "file_id": 9, "page_url": "https://gamebanana.com/mods/512", "version": "1.3", "submitter_name": "Sun" });
    for (id, node, name, folder, body, about, pics) in [
        (ids[0], Some("n2"), "Beach Day!", "Beach Day", "Beach Day.7z", info(j!({ "author": "", "description": "Two colours", "version": "", "url": "", "age_rating": "R", "tags": ["swim"], "custom_data": { "gamebanana": gb } })), j!([{ "scope": "preview_cache", "path": "1.png" }])),
        (ids[1], Some("n2"), "Maid", "Maid", "Maid.zip", info(j!({ "author": "Petra", "description": "", "version": "2", "url": "https://gamebanana.com/mods/42", "age_rating": "G", "tags": [], "custom_data": {} })), j!([{ "scope": "container", "path": ".d3dxmeta/previews/own.png" }])),
        (ids[2], None, "", "Coat", "Coat", info(j!({ "author": "", "description": "", "version": "", "url": "", "age_rating": "G", "tags": [], "custom_data": {} })), j!([])),
    ] {
        c.execute("INSERT INTO mods VALUES (?1, 'zzz-1', ?2, ?3, ?4, ?5, '', ?6, ?7, '2026-11-01T10:00:00')", params![id, node, name, folder, body, about, pics.to_string()]).unwrap();
    }
    c.execute_batch(&format!("INSERT INTO deployment_records VALUES ('{}', 'active', ''), ('{}', 'absent', ''), ('{}', 'disabled', '')", ids[0], ids[1], ids[2])).unwrap();
    drop(c);
    let preset = |id: &str, name: &str, first: bool, mods: Value, looks: Value| j!({ "id": id, "name": name, "description": if first { "" } else { "Evening" }, "game_id": "zzz-1", "is_default": first, "character_mods": mods, "mod_variants": looks, "created_at": "2026-11-01T10:00:00", "updated_at": "2026-11-01T10:00:00" });
    json(&app.join("data/presets.json"), j!({ "version": 2, "presets": [
        preset("default_zzz-1", "默认", true, j!({ "n2": [ids[0]] }), j!({ ids[0]: null })), preset("p2", "Night", false, j!({ "n2": [ids[1]], "": [ids[2]] }), j!({ ids[1]: "look1", ids[2]: null })),
    ] }));
    let before = state(&app);

    let res = bring(&db, &env, "d3dxplus");
    assert_eq!(mods_of(&db, "zzz").len(), 3, "{:?}", res.notes);
    let beach = named(&db, "zzz", "Beach Day!");
    assert_eq!((beach.enabled, page(&beach), beach.nsfw, beach.notes.as_deref(), beach.tags.clone(), beach.character.as_deref(), beach.preview.is_some()), (true, Some(512), true, Some("Two colours"), vec!["swim".to_string()], Some("Ellen Joe"), true));
    let maid = named(&db, "zzz", "Maid");
    assert_eq!((maid.enabled, page(&maid), maid.character.as_deref(), maid.preview.is_some()), (false, Some(42), Some("Ellen Joe"), true));
    assert!(fs::read_to_string(Path::new(&maid.path).join("mod.ini")).unwrap().contains("VK_F9"), "with the key the player changed");
    let coat = named(&db, "zzz", "Coat");
    assert_eq!((coat.enabled, coat.rel_path.as_str()), (false, format!("DISABLED_{}_Coat", &ids[2][..12]).as_str()));
    // gachamod has a Default of its own
    assert_eq!(res.profiles, ["Default (d3dxSkinManage-Plus)", "Night"]);
    assert_eq!(profile_mods(&db, "zzz", "Default (d3dxSkinManage-Plus)"), ["Beach Day"]);
    assert_eq!(profile_mods(&db, "zzz", "Night").len(), 2);
    assert!(state(&app) == before);
    fs::remove_dir_all(&root).unwrap();
}

/// ModDeck 3.2.0 and 4.0: the folder of a game with two loaders is in a profile of its own, and a folder with a name of the
/// player's is somebody's in `characters.json`.
#[test]
fn moddeck_3_and_4() {
    for four in [false, true] {
        let root = temp("moddeck4");
        let (db, env) = setup("ww", &root);
        mod_at(&env.mods.join("My favourite/Dress"));
        mod_at(&env.mods.join("My favourite/DISABLED_Coat"));
        put(&env.mods.join("My favourite/Dress/.preview.png"), PNG);
        let game = if four { j!({ "modsPath": "D:\\Wuthering Waves\\Client\\Content\\Paks\\~mods", "engine": "ue-pak", "engineProfiles": { "xxmi": { "modsPath": env.mods }, "ue-pak": { "modsPath": "D:\\Wuthering Waves\\Client\\Content\\Paks\\~mods" } } }) } else { j!({ "modsPath": env.mods, "launchArgs": "" }) };
        let home = root.join("Roaming/ModDeck");
        json(&home.join("settings.json"), j!({ "schemaVersion": if four { 4 } else { 3 }, "activeGameId": "wuthering-waves", "games": { "wuthering-waves": game }, "customGames": [], "ui": { "language": "auto" } }));
        json(&home.join("characters.json"), j!({ "schemaVersion": 1, "games": { "wuthering-waves": { "My favourite": { "displayName": "Favourite", "canonicalEnName": "Changli", "kind": "character", "note": "best" } } }, "rosterInitialized": { "wuthering-waves": 1.0 } }));
        json(&home.join("presets/wuthering-waves/roster-presets.json"), j!({ "schemaVersion": 1, "gameId": "wuthering-waves", "presets": [{ "id": "roster-1", "name": "Evening", "gameId": "wuthering-waves", "updatedAt": 1, "assignments": { "My favourite": { "modName": "Coat", "presetId": "v1", "mods": [{ "modName": "Coat", "presetId": "v1" }] } } }] }));
        json(&home.join("presets/wuthering-waves/My favourite/Coat.json"), j!([{ "id": "__default__", "name": "默认", "modName": "Coat", "characterFolder": "My favourite", "activeIniFiles": ["mod.ini"], "variables": { "$\\mod.ini\\swapvar": "0" }, "updatedAt": 0 }, { "id": "v1", "name": "Long", "modName": "Coat", "characterFolder": "My favourite", "activeIniFiles": ["mod.ini"], "variables": { "$\\mod.ini\\swapvar": "2" }, "updatedAt": 1 }]));
        let res = bring(&db, &env, "moddeck");
        assert_eq!(profile_mods(&db, "ww", "Evening"), ["My favourite/DISABLED_Coat"], "{:?}", res.notes);
        for n in ["Dress", "Coat"] { assert_eq!(named(&db, "ww", n).character.as_deref(), Some("Changli"), "{n}"); }
        assert!(named(&db, "ww", "Dress").preview.is_some());
        fs::remove_dir_all(&root).unwrap();
    }
}

/// Mod 管家 1.5.83, and its data folder from before 1.5.72: pictures are paths from Mods as they were when they were picked, the second
/// of two mods with one name has "#1" behind its id, and repositories lie anywhere.
#[test]
fn butler_1_5_83() {
    for (dir, root_key) in [(".mod-manager", "xxmi_root"), (".zzmi-manager", "zzmi_root")] {
        let root = temp("butler1583");
        let (db, env) = setup("zzz", &root);
        mod_at(&env.mods.join("Agents/Ellen/Maid"));
        put(&env.mods.join("Agents/Ellen/Maid/preview.png"), PNG);
        put(&env.mods.join("Agents/Ellen/Maid/shots/two.png"), b"\x89PNG\r\n\x1a\ntwo");
        mod_at(&env.mods.join("Agents/Jane/DISABLED_Coat"));
        mod_at(&root.join("Repository/Miyabi/Snow"));
        let maid = j!("Agents/Ellen/DISABLED_Maid/shots/two.png");
        json(&root.join("Home").join(dir).join("config.json"), j!({ "schema": 2, "active_game": "zzmi", "theme": "dark", "lang": "zh", "enabled_games": ["zzmi"], "games": { "zzmi": {
            root_key: root.join("XXMI root"), "importer": "ZZMI", "mods_dir": env.mods, "libraries": [], "libs_abs": [root.join("Repository")], "custom_dirs": [], "char_overrides": { "Agents/Jane/Coat": "Jane Doe" },
            "thumb_overrides": { "Agents/Ellen/Maid": maid, "Agents/Ellen/DISABLED_Maid": maid }, "pinned_mods": ["Agents/Jane/Coat#1"], "pinned_cats": [], "pinned_chars": [], "usage": {}, "views": {} } } }));
        json(&root.join("Home").join(dir).join("presets.json"), j!({ "zzmi": { "Night": { "enabled": ["Agents/Jane/Coat#1", "Agents/Ellen/Maid"], "total": 2, "saved": 1_790_000_000.5 } } }));
        let res = bring(&db, &env, "butler");
        let maid = named(&db, "zzz", "Maid");
        assert_eq!(fs::read(maid.preview.as_ref().unwrap()).unwrap(), b"\x89PNG\r\n\x1a\ntwo", "the cover the player picked: {:?}", res.notes);
        let coat = named(&db, "zzz", "Coat");
        assert_eq!((coat.favorite, coat.character.as_deref()), (true, Some("Jane Doe")));
        assert!(!named(&db, "zzz", "Snow").enabled);
        assert_eq!(profile_mods(&db, "zzz", "Night"), ["Agents/Ellen/Maid", "Agents/Jane/DISABLED_Coat"]);
        undo(&db, &root.join("data"), &res.undo).unwrap();
        assert_eq!(state(&env.mods).iter().filter(|(p, _)| p.contains("preview")).count(), 1, "{:?}", state(&env.mods).iter().map(|x| &x.0).collect::<Vec<_>>());
        fs::remove_dir_all(&root).unwrap();
    }
}

/// Eous Modify 0.0.8: a picture the player picked is `mod_preview.<ext>` beside the mod's own.
#[test]
fn eous_0_0_8() {
    let root = temp("eous008");
    let (db, env) = setup("zzz", &root);
    let dir = env.mods.join("agents/ellen-joe/DISABLED_Maid");
    mod_at(&dir);
    put(&dir.join("preview.png"), PNG);
    put(&dir.join("mod_preview.png"), b"\x89PNG\r\n\x1a\nmine");
    let file = root.join("Roaming/com.eousmodify.modmanager/eous-modify.db");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let c = Connection::open(&file).unwrap();
    c.execute_batch("
        CREATE TABLE categories (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT UNIQUE NOT NULL, slug TEXT UNIQUE NOT NULL);
        CREATE TABLE agents (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, full_name TEXT, slug TEXT UNIQUE NOT NULL, details TEXT, base_image TEXT, custom_image TEXT, is_builtin INTEGER NOT NULL DEFAULT 0);
        CREATE TABLE mods (id INTEGER PRIMARY KEY AUTOINCREMENT, agent_id INTEGER, category_id INTEGER, category_item_id INTEGER, name TEXT NOT NULL, folder_name TEXT NOT NULL UNIQUE, image_filename TEXT, author TEXT);
        CREATE TABLE mod_groups (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, base_image TEXT);
        CREATE TABLE mod_group_members (group_id INTEGER NOT NULL, mod_id INTEGER NOT NULL UNIQUE, PRIMARY KEY (group_id, mod_id));
        CREATE TABLE settings (key TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL);
        INSERT INTO agents (name, full_name, slug, is_builtin) VALUES ('Ellen', 'Ellen Joe', 'ellen-joe', 1);
        INSERT INTO mods (agent_id, name, folder_name, image_filename, author) VALUES (1, 'Maid dress', 'agents/ellen-joe/Maid', 'mod_preview.png', 'Petra');
        INSERT INTO mod_groups (name) VALUES ('Dresses'); INSERT INTO mod_group_members VALUES (1, 1);
        INSERT INTO settings VALUES ('migration_drop_presets', 'true');").unwrap();
    c.execute("INSERT INTO settings VALUES ('mods_folder_path', ?1)", [env.mods.to_string_lossy()]).unwrap();
    drop(c);
    let res = bring(&db, &env, "eous");
    let maid = named(&db, "zzz", "Maid dress");
    assert_eq!((maid.enabled, maid.character.as_deref(), maid.tags.clone()), (false, Some("Ellen Joe"), vec!["Dresses".to_string()]));
    assert_eq!(fs::read(maid.preview.as_ref().unwrap()).unwrap(), b"\x89PNG\r\n\x1a\nmine", "{:?}", res.notes);
    undo(&db, &root.join("data"), &res.undo).unwrap();
    assert_eq!(fs::read(dir.join("preview.png")).unwrap(), PNG);
    fs::remove_dir_all(&root).unwrap();
}

/// FlairX 4.0.8 with the XXMI it brings along: its mods are in there, not in the player's Mods folder. A preset names folders, and
/// leaves the categories out that the player took out of its shuffle.
#[test]
fn flairx_4_0_8() {
    let root = temp("flairx408");
    let (db, env) = setup("gi", &root);
    let app = root.join("Home/Desktop/FlairX Mod Manager/app");
    let mods = app.join("XXMI/GIMI/Mods");
    let details = |url: &str, adult: bool| j!({ "author": "unknown", "url": url, "character": "other", "isNSFW": adult, "modBroken": false, "statusKeeperSync": true, "dateChecked": "2026-08-01T00:00:00.0000000Z", "dateUpdated": "2026-08-01T00:00:00.0000000Z", "hotkeys": [] });
    for (m, d) in [("Hu Tao/Ghost", details("https://gamebanana.com/mods/42", true)), ("Hu Tao/DISABLED_Dress", details("https://", false)), ("Other/Menu", details("", false))] { mod_at(&mods.join(m)); json(&mods.join(m).join("mod.json"), d); }
    put(&mods.join("Hu Tao/Ghost/preview001.jpg"), PNG);
    put(&mods.join("Hu Tao/catprev.jpg"), PNG);
    put(&app.join("XXMI/GIMI/d3dx.ini"), b"[Loader]\ntarget = GenshinImpact.exe\n");
    json(&app.join("Settings/Settings.json"), j!({ "XXMIRootDirectory": ".\\XXMI", "GameXXMIRootPaths": {}, "Theme": "Auto", "SelectedGameIndex": 1, "HideNSFWMods": true, "ShuffleExcludedCategories": { "GIMI": ["Other"] } }));
    json(&app.join("Settings/Favorites.json"), j!({ "FavoriteCategories": {}, "FavoriteMods": { "GIMI": ["Dress"] } }));
    json(&app.join("Settings/Presets/GI/Evening.json"), j!({ "Ghost": false, "Dress": true }));
    json(&app.join("Settings/Presets/ZZ/Not here.json"), j!({ "Maid": true }));
    let before = state(&app);
    let res = bring(&db, &env, "flairx");
    let (ghost, dress, menu) = (named(&db, "gi", "Ghost"), named(&db, "gi", "Dress"), named(&db, "gi", "Menu"));
    assert_eq!((ghost.enabled, page(&ghost), ghost.nsfw, ghost.character.as_deref(), ghost.preview.is_some()), (true, Some(42), true, Some("Hu Tao"), true), "{:?}", res.notes);
    assert_eq!((dress.enabled, dress.favorite, dress.notes.as_deref()), (false, true, None), "https:// is no page");
    assert!(menu.enabled && menu.character.is_none());
    assert_eq!(res.profiles, ["Evening"]);
    assert_eq!(profile_mods(&db, "gi", "Evening"), ["Hu Tao/DISABLED Dress", "Other/Menu"]);
    assert!(state(&app) == before);
    fs::remove_dir_all(&root).unwrap();

    // told to use the player's own XXMI, only its presets and hearts are elsewhere
    let root = temp("flairx408own");
    let (db, mut env) = setup("gi", &root);
    env.mods = root.join("My XXMI/GIMI/Mods");
    mod_at(&env.mods.join("Hu Tao/DISABLED_Dress"));
    games::save_paths(&db.lock().unwrap(), "gi", &games::GamePaths { mods_dir: Some(env.mods.to_string_lossy().into()), ..Default::default() }).unwrap();
    let app = root.join("Home/Desktop/FlairX/app");
    json(&app.join("Settings/Settings.json"), j!({ "GameXXMIRootPaths": { "GIMI": root.join("My XXMI") } }));
    json(&app.join("Settings/Presets/GI/Evening.json"), j!({ "Dress": true }));
    bring(&db, &env, "flairx");
    assert_eq!(profile_mods(&db, "gi", "Evening"), ["Hu Tao/DISABLED_Dress"]);
    fs::remove_dir_all(&root).unwrap();
}

/// Simple ModSwapper 3.0: presets by the path of Mods as its window shows it, marks by the mods' folders, and the mods the player
/// marked as broken in a third folder.
#[test]
fn modswapper_3_0() {
    let root = temp("swapper30");
    let (db, env) = setup("gi", &root);
    let loader = env.mods.parent().unwrap().to_path_buf();
    mod_at(&env.mods.join("Kimono"));
    mod_at(&loader.join("disabledMods/Ghost"));
    mod_at(&loader.join("brokenMods/Old Coat"));
    let app = root.join("Home/Desktop/ModManager3.0");
    let key = env.mods.to_string_lossy().replace('\\', "/");
    json(&app.join("mod_presets.json"), j!({ key: { "Evening": { "enabled": ["Ghost"], "disabled": ["Kimono"] }, "Both": { "enabled": ["Kimono", "Ghost"], "disabled": [] } }, "D:/Another/Mods": { "Not here": { "enabled": ["Kimono"], "disabled": [] } } }));
    json(&app.join("modswapper.json"), j!({ "Ghost": { "nsfw": true, "favorite": false }, "Kimono": { "favorite": true, "sfw": true } }));
    let res = bring(&db, &env, "modswapper");
    let mut made = res.profiles.clone();
    made.sort();
    assert_eq!(made, ["Both", "Evening"], "{:?}", res.notes);
    assert_eq!(profile_mods(&db, "gi", "Evening"), ["DISABLED Ghost"]);
    assert_eq!(profile_mods(&db, "gi", "Both"), ["DISABLED Ghost", "Kimono"]);
    assert!(named(&db, "gi", "Ghost").nsfw && named(&db, "gi", "Kimono").favorite && !named(&db, "gi", "Kimono").nsfw);
    assert!(!named(&db, "gi", "Old Coat").enabled);
    fs::remove_dir_all(&root).unwrap();
}

/// EFMI Mod Manager 2.0: names, pictures and groups by the mods' folders in the file beside its program, and where a mod is from in
/// the mod's own folder.
#[test]
fn efmimm_2_0() {
    let root = temp("efmi20");
    let (db, env) = setup("ef", &root);
    let game = env.mods.parent().unwrap().to_path_buf();
    mod_at(&env.mods.join("perlica_dress_v3"));
    json(&env.mods.join("perlica_dress_v3/.efmi_mod_manager/source.json"), j!({ "instance_id": "6b1c", "provider": "gamebanana", "submission_id": 42, "file_id": 9, "folder_name": "perlica_dress_v3", "path": env.mods.join("perlica_dress_v3"), "file_name": "dress.zip", "file_size": 10, "file_md5": "", "file_version": "3", "file_description": "", "file_date_added": 1, "source_url": "https://gamebanana.com/mods/42", "installed_at": 2 }));
    put(&env.mods.join("perlica_dress_v3/.efmi_mod_manager/cover.jpg"), PNG);
    mod_at(&game.join("Disabled_Mods/coat"));
    put(&root.join("Pictures/coat.png"), PNG);
    json(&root.join("Home/Desktop/EFMI_Mod_Manager_v2.0/mod_manager_config.json"), j!({ "schema_version": 1, "language": "auto", "game_path": game, "mod_notes": { "perlica_dress_v3": "Summer dress" }, "mod_images": { "perlica_dress_v3": ".efmi_mod_manager\\cover.jpg", "coat": root.join("Pictures/coat.png") }, "mod_groups": { "Perlica": ["perlica_dress_v3", "coat"] }, "group_order": ["Perlica"], "collapsed_groups": [], "installed_sources": {} }));
    let res = bring(&db, &env, "efmimm");
    let dress = named(&db, "ef", "Summer dress");
    assert_eq!((dress.enabled, page(&dress), dress.tags.clone(), dress.preview.is_some()), (true, Some(42), vec!["Perlica".to_string()], true), "{:?}", res.notes);
    let coat = named(&db, "ef", "coat");
    assert_eq!((coat.enabled, coat.preview.is_some()), (false, true));
    assert!(root.join("Pictures/coat.png").is_file());
    fs::remove_dir_all(&root).unwrap();
}

/// Modmanager 0.2: `Mods Disabled` keeps every mod, and one that is on is a copy in Mods, which a fixer can have changed since.
#[test]
fn modmanager_0_2() {
    let root = temp("modmanager02");
    let (db, env) = setup("gi", &root);
    let all = env.mods.parent().unwrap().join("Mods Disabled");
    mod_at(&all.join("Kimono"));
    mod_at(&all.join("Ghost"));
    put(&env.mods.join("Kimono/mod.ini"), b"[TextureOverrideKimono]\nhash = 99998888\n");
    let res = bring(&db, &env, "modmanager");
    assert_eq!((mods_of(&db, "gi").len(), named(&db, "gi", "Kimono").enabled, named(&db, "gi", "Ghost").enabled), (2, true, false), "{:?}", res.notes);
    fs::remove_dir_all(&root).unwrap();
}

/// A move and its Undo leave nothing of gachamod's in the manager's folder.
#[test]
fn undo_takes_gachamods_files_along() {
    let root = temp("undo-clean");
    let (db, env) = setup("zzz", &root);
    let lib = root.join("Home/XX/source");
    for m in ["Beach", "Coat"] { mod_at(&lib.join(m)); }
    let mut src = Source::new("xxmm", "XX Mod Manager", &[], &lib);
    src.outside = outside_from(&lib, false);
    let res = run(&db, &env, src, Mode::Move).unwrap();
    assert_eq!(res.added.len(), 2);
    undo(&db, &root.join("data"), &res.undo).unwrap();
    let left: Vec<PathBuf> = walkdir::WalkDir::new(&lib).into_iter().flatten().map(|e| e.into_path()).filter(|p| p.is_file()).collect();
    assert!(left.len() == 2 && left.iter().all(|p| p.ends_with("mod.ini")), "{left:?}");
    fs::remove_dir_all(&root).unwrap();
}
