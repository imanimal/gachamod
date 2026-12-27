//! Managers of `.pak` mods for Silver Palace, with files as their own code writes them: Aurora Launcher 2.4.1
//! (shared/games/sp.rs, capabilities.rs), Silverium 2.1.0 (storage.ts, modManager.ts) and Silver Palace Mod Manager 1.3.0
//! (app.py install_from_archive).

use super::tests::{json, temp};
use super::*;
use serde_json::json as j;

/// A set as they come: the `.pak` with this ending behind it ("" when on).
fn set(dir: &Path, stem: &str, end: &str) {
    fs::create_dir_all(dir).unwrap();
    fs::write(dir.join(format!("{stem}.pak{end}")), b"pak").unwrap();
    fs::write(dir.join(format!("{stem}.utoc")), format!("toc of {stem}")).unwrap();
    fs::write(dir.join(format!("{stem}.ucas")), format!("data of {stem}")).unwrap();
}

fn env_of(db: &Db, game: &str, mods: &Path, roaming: Option<PathBuf>, search: Vec<PathBuf>) -> Env {
    Env { game: game.into(), mods: mods.into(), roaming, local: None, home: None, search, picked: None, library: crate::paks::library(db, game).unwrap(), known: Default::default() }
}

fn silver_palace(tag: &str) -> (PathBuf, Shared, Env) { silver_palace_with(tag, |_| Db::memory().unwrap()) }
/// With a data folder of its own: where programs of mods were put is noted there, and with one for all tests each would tidy up after the others.
fn silver_palace_alone(tag: &str) -> (PathBuf, Shared, Env) {
    silver_palace_with(tag, |root| { fs::create_dir_all(root.join("data")).unwrap(); Db::open(&root.join("data/gachamod.sqlite")).unwrap() })
}
fn silver_palace_with(tag: &str, db: impl Fn(&Path) -> Db) -> (PathBuf, Shared, Env) {
    let root = temp(tag);
    let game = root.join("SilverPalaceLauncherGlobal/Silver Palace");
    let mods = root.join("lib");
    fs::create_dir_all(game.join("SilverPalace/Content/Paks")).unwrap();
    fs::create_dir_all(&mods).unwrap();
    fs::write(game.join("SilverPalaceClient.exe"), b"").unwrap();
    let db = db(&root);
    games::save_paths(&db, "sp", &games::GamePaths { game_dir: Some(game.to_string_lossy().into()), mods_dir: Some(mods.to_string_lossy().into()), ..Default::default() }).unwrap();
    let env = env_of(&db, "sp", &mods, Some(root.join("Roaming")), vec![root.join("Desktop"), game]);
    (root, std::sync::Arc::new(std::sync::Mutex::new(db)), env)
}

/// What came in, by name: on or off, its GameBanana page, and its `.pak` files.
fn library_now(db: &Shared) -> Vec<(String, bool, Option<u64>, Vec<String>)> {
    let mut v: Vec<_> = library::scan(db, "sp").unwrap().into_iter().map(|m| {
        let mut paks: Vec<String> = fs::read_dir(&m.path).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.contains(".pak")).collect();
        paks.sort();
        (m.name, m.enabled, m.source.map(|s| s.mod_id), paks)
    }).collect();
    v.sort();
    v
}

fn source(env: &Env, id: &str) -> Source { read_all(env).into_iter().find(|s| s.id == id).unwrap_or_else(|| panic!("{id} is found")) }

#[test]
fn aurora_2_4() {
    let (root, db, env) = silver_palace("aurora");
    let home = env.search[1].join("SilverPalace/Content/Paks/AuroraMods");
    set(&home.join("Munin/Cafe Knit"), "Knit_99_P", "");
    set(&home.join("Old Coat"), "Coat_98_P", ".disabled");
    // left out of one start without mods: it is on
    set(&home.join("Hat"), "Hat_97_P", ".llc");
    // two that lie in the folder itself
    set(&home, "HideUID_99_P", "");
    set(&home, "Clear_96_P", ".disabled");
    let src = source(&env, "aurora");
    assert_eq!(src.outside.len(), 5);
    let res = run(&db, &env, src, Mode::Copy).unwrap();
    assert_eq!(res.added.len(), 5, "{:?}", res.notes);
    let now = library_now(&db);
    let on: Vec<(&str, bool)> = now.iter().map(|m| (m.0.as_str(), m.1)).collect();
    assert_eq!(on, [("Cafe Knit", true), ("Clear_96_P", false), ("Hat", true), ("HideUID_99_P", true), ("Old Coat", false)]);
    assert!(now.iter().all(|m| m.3.len() == 1 && m.3[0].ends_with("_P.pak")), "every .pak has its own name again: {now:?}");
    assert!(home.join("Old Coat/Coat_98_P.pak.disabled").is_file() && home.join("HideUID_99_P.pak").is_file(), "Aurora's stay as they are");
    fs::remove_dir_all(&root).unwrap();
}

/// Aurora's modules and scripts, and programs and scripts somebody put beside the exe: each a mod here, off when it was off. What was a loader's or
/// UE4SS's own, or lies in Aurora's folders, stays.
#[test]
fn programs_from_aurora_and_by_hand() {
    let (root, db, env) = silver_palace_alone("aurora-asi");
    let own = root.join("Roaming/Aurora/UserData/ThirdParty/sp/Modules");
    let win = env.search[1].join("SilverPalace/Binaries/Win64");
    for d in [&own, &win.join("ue4ss/Mods/Chests/Scripts"), &win.join("ue4ss/Mods/Clock/Scripts"), &win.join("ue4ss/Mods/Idle/Scripts"), &win.join("ue4ss/Mods/Keybinds/Scripts")] { fs::create_dir_all(d).unwrap(); }
    fs::write(win.join("SilverPalaceClient-Win64-Shipping.exe"), b"").unwrap();
    // what loads them there is theirs too: the ASI loader, and UE4SS with its own way in
    let wide = |s: &str| s.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
    for (f, s) in [("winmm.dll", "Ultimate ASI Loader"), ("dwmapi.dll", "UE4SS.dll"), ("ue4ss/UE4SS.dll", "ue4ss")] { fs::write(win.join(f), wide(s)).unwrap(); }
    for (f, b) in [(own.join("Lock.asi"), "lock"), (own.join("Keys.asi.disabled"), "keys"), (win.join("Hand.asi"), "hand"), (win.join("Hand.ini"), "x=1"), (win.join("SomeBypass.asi"), "loader"),
        (win.join("ue4ss/Mods/Chests/Scripts/main.lua"), "chests"), (win.join("ue4ss/Mods/Clock/Scripts/main.lua"), "clock"), (win.join("ue4ss/Mods/Clock/enabled.txt"), ""), (win.join("ue4ss/Mods/Clock/place.txt"), "10,20"),
        (win.join("ue4ss/Mods/Idle/Scripts/main.lua"), "idle"), (win.join("ue4ss/Mods/Keybinds/Scripts/main.lua"), "ue4ss"), (win.join("ue4ss/Mods/mods.txt"), "Chests : 1\nIdle : 0\nKeybinds : 1")] { fs::write(f, b).unwrap(); }
    let res = run(&db, &env, source(&env, "aurora"), Mode::Copy).unwrap();
    assert_eq!(res.added.len(), 2, "{:?}", res.notes);
    let res = run(&db, &env, source(&env, "byhand"), Mode::Copy).unwrap();
    assert_eq!(res.added.len(), 4, "{:?}", res.notes);
    let mut now: Vec<(String, bool, bool)> = library::scan(&db, "sp").unwrap().into_iter().map(|m| (m.name, m.enabled, m.code)).collect();
    now.sort();
    assert_eq!(now, [("Chests", true), ("Clock", true), ("Hand", true), ("Idle", false), ("Keys", false), ("Lock", true)].map(|(n, on)| (n.to_string(), on, true)));
    let of = |name: &str| library::list(&db.lock().unwrap(), "sp").unwrap().into_iter().find(|m| m.name == name).unwrap();
    assert_eq!(fs::read_to_string(Path::new(&of("Hand").path).join("Win64/Hand.ini")).unwrap(), "x=1");
    assert_eq!(fs::read_to_string(Path::new(&of("Clock").path).join("Win64/ue4ss/Mods/Clock/place.txt")).unwrap(), "10,20", "what the script saved comes along");
    crate::paks::sync(&db, "sp", true).unwrap();
    assert!(win.join("Lock.asi").is_file() && win.join("Hand.asi").is_file(), "their loaders are enough: {:?}", listed(&win));
    assert!(own.join("Lock.asi").is_file() && own.join("Keys.asi.disabled").is_file());
    assert!(!read_all(&env).iter().any(|s| s.id == "byhand" && s.outside.iter().any(|o| o.rel.contains("Clock"))), "it isn't offered again");
    // what the script saves goes on coming home, though its folder was there before gachamod
    fs::write(win.join("ue4ss/Mods/Clock/place.txt"), "30,40").unwrap();
    fs::write(win.join("ue4ss/Mods/Clock/size.txt"), "2").unwrap();
    let two = [of("Clock").id, of("Hand").id];
    library::set_enabled(&db.lock().unwrap(), "sp", &two, false).unwrap();
    crate::paks::sync(&db, "sp", true).unwrap();
    assert!(!win.join("ue4ss/Mods/Clock").exists() && !win.join("Hand.asi").exists() && !win.join("Hand.ini").exists(), "off takes them out: {:?}", listed(&win));
    let home = Path::new(&of("Clock").path).join("Win64/ue4ss/Mods/Clock");
    assert_eq!(["place.txt", "size.txt"].map(|f| fs::read_to_string(home.join(f)).unwrap()), ["30,40", "2"]);
    assert!(win.join("ue4ss/Mods/Keybinds/Scripts/main.lua").is_file() && win.join("ue4ss/Mods/mods.txt").is_file() && win.join("ue4ss/UE4SS.dll").is_file() && win.join("SomeBypass.asi").is_file() && win.join("winmm.dll").is_file() && win.join("dwmapi.dll").is_file());
    drop(db);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn silverium_2_1() {
    let (root, db, env) = silver_palace("silverium");
    let home = root.join("Roaming/Silverium");
    json(&home.join("config.json"), j!({ "language": "en", "launcherPath": "", "managedLibraryPath": root.join("My mods"), "ue5PakModsPath": "" }));
    set(&root.join("My mods/Cafe Knit"), "Knit_99_P", "");
    json(&root.join("My mods/Cafe Knit/.silverium-gb.json"), j!({ "gbModId": 759277, "gbFileId": 1, "gbVersion": "0.4", "savedAt": "2026-12-23T10:00:00.000Z" }));
    set(&root.join("My mods/Old Coat"), "Coat_98_P", "");
    // one for XXMI, which this game's mods aren't
    fs::create_dir_all(root.join("My mods/Bodice")).unwrap();
    fs::write(root.join("My mods/Bodice/mod.ini"), "[TextureOverrideA]\nhash = 11223344\n").unwrap();
    set(&env.search[1].join("SilverPalace/Binaries/Win64/SilveriumMods/Cafe Knit"), "Knit_99_P", "");
    let res = run(&db, &env, source(&env, "silverium"), Mode::Copy).unwrap();
    assert_eq!(res.added.len(), 2, "{:?}", res.notes);
    let now = library_now(&db);
    assert_eq!(now.iter().map(|m| (m.0.as_str(), m.1, m.2)).collect::<Vec<_>>(), [("Cafe Knit", true, Some(759277)), ("Old Coat", false, None)]);
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn silver_palace_mod_manager_1_3() {
    let (root, db, env) = silver_palace("spmm");
    let data = root.join("Desktop/SilverPalaceModManager/data");
    set(&data.join("library/gb759277/Knit"), "Knit_99_P", "");
    set(&data.join("library/local_1"), "Coat_98_P", "");
    json(&data.join("mods.json"), j!({
        "gb759277": { "key": "gb759277", "source": "gamebanana", "modId": 759277, "fileId": 2, "name": "Munin Cafe Knit", "charId": 52723, "charName": "Munin", "author": "DesirexX", "nsfw": false, "version": "0.4", "kinds": ["pak"], "variant": 0, "active": true, "installed": [] },
        "local_1": { "key": "local_1", "name": "Old Coat", "charName": "", "active": false, "installed": [] },
        "../../outside": { "name": "Never", "active": true },
    }));
    let res = run(&db, &env, source(&env, "spmm"), Mode::Copy).unwrap();
    assert_eq!(res.added.len(), 2, "{:?}", res.notes);
    let now = library_now(&db);
    assert_eq!(now.iter().map(|m| (m.0.as_str(), m.1, m.2)).collect::<Vec<_>>(), [("Munin Cafe Knit", true, Some(759277)), ("Old Coat", false, None)]);
    fs::remove_dir_all(&root).unwrap();
}

/// A folder picked on the real PC is only read by a sandbox copy, also when the mods should have moved.
#[test]
fn a_sandbox_copy_never_moves_real_mods() {
    let (real, sandbox) = (temp("sb-real"), temp("sb"));
    set(&real.join("data/library/munin"), "Knit_99_P", "");
    json(&real.join("data/mods.json"), j!({ "munin": { "name": "Cafe Knit", "active": true } }));
    crate::sandbox::make_fresh(&sandbox, &["sp".into()], crate::sandbox::Has::Games).unwrap();
    let db: Shared = std::sync::Arc::new(std::sync::Mutex::new(Db::memory().unwrap()));
    crate::sandbox::with_root(&sandbox, || {
        let mods = sandbox.join("data/Silver Palace/Mods");
        fs::create_dir_all(&mods).unwrap();
        let game = games::discover(None).remove(0).game_dir.unwrap();
        games::save_paths(&db.lock().unwrap(), "sp", &games::GamePaths { game_dir: Some(game.to_string_lossy().into()), mods_dir: Some(mods.to_string_lossy().into()), ..Default::default() }).unwrap();
        let res = import(&db, "sp", "spmm", &MigrateOptions { mode: Mode::Move, picked: Some(real.to_string_lossy().into()), ..Default::default() }).unwrap();
        assert_eq!(res.added.len(), 1, "{:?}", res.notes);
    });
    assert!(["pak", "utoc", "ucas"].iter().all(|x| real.join("data/library/munin/Knit_99_P").with_extension(x).is_file()));
    for d in [&real, &sandbox] { fs::remove_dir_all(d).unwrap(); }
}

/// A set put in the game's folder by hand comes in, and from then on goes in and out of there with its switch.
#[test]
fn put_there_by_hand() {
    let (root, db, env) = silver_palace("byhand");
    let paks = env.search[1].join("SilverPalace/Mods/SpLocalContent/Content/Paks/WindowsClient");
    set(&paks, "ClarityFix_99_P", "");
    set(&paks.join("Hat"), "Hat_P", "");
    fs::write(paks.ancestors().nth(3).unwrap().join("SpLocalContent.uplugin"), b"{}").unwrap();
    set(&env.search[1].join("SilverPalace/Content/Paks/~mods/Bunny"), "Bunny_P", "");
    let res = run(&db, &env, source(&env, "byhand"), Mode::Copy).unwrap();
    assert_eq!(res.added.len(), 3, "{:?}", res.notes);
    let now = library_now(&db);
    assert_eq!(now.iter().map(|m| (m.0.as_str(), m.1)).collect::<Vec<_>>(), [("Bunny", false), ("ClarityFix_99_P", true), ("Hat", true)]);
    assert!(!read_all(&env).iter().any(|s| s.id == "byhand" && s.outside.iter().any(|o| o.rel.contains("Clarity"))), "it isn't offered again");
    crate::paks::sync(&db, "sp", true).unwrap();
    assert_eq!(paks_in(&paks), ["ClarityFix_99_P.pak", "Hat_P.pak"], "each once");
    let on: Vec<String> = library::list(&db.lock().unwrap(), "sp").unwrap().into_iter().filter(|m| m.enabled).map(|m| m.id).collect();
    library::set_enabled(&db.lock().unwrap(), "sp", &on, false).unwrap();
    crate::paks::sync(&db, "sp", true).unwrap();
    assert_eq!(paks_in(&paks), [""; 0], "off takes them out of the game, the one in a folder of its own too");
    assert!(paks.ancestors().nth(3).unwrap().join("SpLocalContent.uplugin").is_file(), "the plugin file was theirs");
    fs::remove_dir_all(&root).unwrap();
}

// ── Neverness to Everness ──

fn everness(tag: &str) -> (PathBuf, Shared, Env, PathBuf) {
    let root = temp(tag);
    let game = root.join("Neverness To Everness");
    let ht = game.join("Client/WindowsNoEditor/HT");
    let mods = root.join("lib");
    fs::create_dir_all(ht.join("Content/Paks")).unwrap();
    fs::create_dir_all(&mods).unwrap();
    fs::write(game.join("NTEGlobalLauncher.exe"), b"").unwrap();
    let db = Db::memory().unwrap();
    games::save_paths(&db, "nte", &games::GamePaths { game_dir: Some(game.to_string_lossy().into()), mods_dir: Some(mods.to_string_lossy().into()), ..Default::default() }).unwrap();
    let env = env_of(&db, "nte", &mods, None, vec![root.join("Desktop"), game]);
    (root, std::sync::Arc::new(std::sync::Mutex::new(db)), env, ht.join("Content/Paks"))
}

fn paks_in(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = walkdir::WalkDir::new(dir).into_iter().flatten().filter(|e| e.file_type().is_file()).map(|e| e.path().strip_prefix(dir).unwrap().to_string_lossy().replace('\\', "/")).filter(|n| n.contains(".pak")).collect();
    v.sort();
    v
}

/// Mods in `~mods` are the player's until they are brought in. From then on their switch takes them in and out of the game, and
/// taking the import back leaves them in the game as they were.
#[test]
fn everness_mods_put_there_by_hand() {
    let (root, db, env, paks) = everness("nte-hand");
    let mods = paks.join("~mods");
    set(&mods.join("Bunny"), "Bunny_P", "");
    set(&mods, "HideUID_P", "");
    assert!(read_all(&env).iter().all(|s| s.id == "byhand"), "Silver Palace's managers aren't asked");
    let res = run(&db, &env, source(&env, "byhand"), Mode::Copy).unwrap();
    assert_eq!(res.added.len(), 2, "{:?}", res.notes);
    assert!(!read_all(&env).iter().any(|s| s.id == "byhand"), "they aren't offered again");
    crate::paks::sync(&db, "nte", true).unwrap();
    // each once
    assert_eq!(paks_in(&mods), ["Bunny_P.pak", "HideUID_P.pak"]);
    let id = library::list(&db.lock().unwrap(), "nte").unwrap().into_iter().find(|m| m.name == "Bunny").unwrap().id;
    library::set_enabled(&db.lock().unwrap(), "nte", &[id.clone()], false).unwrap();
    crate::paks::sync(&db, "nte", true).unwrap();
    assert_eq!(paks_in(&mods), ["HideUID_P.pak"]);
    library::set_enabled(&db.lock().unwrap(), "nte", &[id], true).unwrap();
    crate::paks::sync(&db, "nte", true).unwrap();

    undo(&db, &root.join("data"), &res.undo).unwrap();
    crate::paks::sync(&db, "nte", true).unwrap();
    assert!(library::list(&db.lock().unwrap(), "nte").unwrap().is_empty());
    assert_eq!(paks_in(&mods), ["Bunny/Bunny_P.pak", "HideUID_P.pak"], "the game has them as they were");
    fs::remove_dir_all(&root).unwrap();
}

/// Aurora's folder is the one Aurora loads, so what it has on is gachamod's to switch once it came in. What is off there stays.
#[test]
fn everness_from_aurora() {
    let (root, db, env, paks) = everness("nte-aurora");
    let home = paks.join("AuroraMods");
    set(&home.join("Hathor/Coat"), "Coat_P", "");
    set(&home.join("Old Coat"), "Old_P", ".disabled");
    let res = run(&db, &env, source(&env, "aurora"), Mode::Copy).unwrap();
    assert_eq!(res.added.len(), 2, "{:?}", res.notes);
    let mut on: Vec<(String, bool)> = library::scan(&db, "nte").unwrap().into_iter().map(|m| (m.name, m.enabled)).collect();
    on.sort();
    assert_eq!(on, [("Coat".to_string(), true), ("Old Coat".to_string(), false)]);
    crate::paks::sync(&db, "nte", true).unwrap();
    assert_eq!(paks_in(&home), ["Coat_P.pak", "Old Coat/Old_P.pak.disabled"]);
    assert!(home.join("Old Coat/Old_P.ucas").is_file(), "the whole set is still there");
    fs::remove_dir_all(&root).unwrap();
}

// ── the last copy ──

fn listed(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = walkdir::WalkDir::new(dir).into_iter().flatten().filter(|e| e.file_type().is_file()).map(|e| e.path().strip_prefix(dir).unwrap().to_string_lossy().replace('\\', "/"))
        .filter(|n| !n.ends_with("gachamod.json") && !n.ends_with(".uplugin")).collect();
    v.sort();
    v
}
fn set_files(stem: &str) -> Vec<String> { ["pak", "ucas", "utoc"].iter().map(|e| format!("{stem}.{e}")).collect() }
fn switch(db: &Shared, game: &str, name: &str, on: bool) {
    let d = db.lock().unwrap();
    let id = library::list(&d, game).unwrap().into_iter().find(|m| m.name == name).unwrap_or_else(|| panic!("{name} is in the library")).id;
    library::set_enabled(&d, game, &[id], on).unwrap();
}
/// gachamod installed again, with nothing of the one before but this Mods folder.
fn new_gachamod(env: &Env, mods: &Path) -> (Shared, Env) {
    fs::create_dir_all(mods).unwrap();
    let db = Db::memory().unwrap();
    games::save_paths(&db, &env.game, &games::GamePaths { game_dir: Some(env.search[1].to_string_lossy().into()), mods_dir: Some(mods.to_string_lossy().into()), ..Default::default() }).unwrap();
    let env = env_of(&db, &env.game, mods, env.roaming.clone(), env.search.clone());
    (std::sync::Arc::new(std::sync::Mutex::new(db)), env)
}

/// The library is gone and the game still has the mods that were on: they may be the last copies.
#[test]
fn a_new_gachamod_leaves_the_mods_of_the_one_before() {
    let sp = |tag: &str| { let (root, db, env) = silver_palace(tag); let at = env.search[1].join("SilverPalace/Mods/SpLocalContent/Content/Paks/WindowsClient"); (root, db, env, at) };
    let nte = |tag: &str| { let (root, db, env, paks) = everness(tag); (root, db, env, paks.join("~mods")) };
    for (root, db, env, at) in [sp("new-sp"), nte("new-nte")] {
        let game = env.game.clone();
        set(&env.mods.join("Bunny"), "Bunny_P", "");
        set(&env.mods.join("Hat"), "Hat_P", "");
        library::scan(&db, &game).unwrap();
        crate::paks::sync(&db, &game, true).unwrap();
        let both = [set_files("Bunny_P"), set_files("Hat_P")].concat();
        assert_eq!(listed(&at), both);
        fs::remove_dir_all(&env.mods).unwrap();

        let (db, env) = new_gachamod(&env, &root.join("lib2"));
        assert_eq!(source(&env, "byhand").outside.len(), 2, "offered before the first sync");
        // a start without mods is no reason either
        crate::paks::sync(&db, &game, false).unwrap();
        crate::paks::sync(&db, &game, true).unwrap();
        assert_eq!(listed(&at), both, "{game}: they stay");
        assert_eq!(source(&env, "byhand").outside.len(), 2, "and after it");

        let res = run(&db, &env, source(&env, "byhand"), Mode::Copy).unwrap();
        assert_eq!(res.added.len(), 2, "{:?}", res.notes);
        assert!(!read_all(&env).iter().any(|s| s.id == "byhand" && !s.outside.is_empty()), "they aren't offered again");
        // from here on they are this library's
        switch(&db, &game, "Bunny_P", false);
        crate::paks::sync(&db, &game, true).unwrap();
        assert_eq!(listed(&at), set_files("Hat_P"));
        fs::remove_dir_all(&root).unwrap();
    }
}

/// Only the database is gone. The mods in the library are its own in the game too, so their switch still works there.
#[test]
fn a_new_gachamod_with_the_library_of_the_one_before() {
    let (root, db, env, paks) = everness("new-same-lib");
    let mods = paks.join("~mods");
    set(&env.mods.join("Bunny"), "Bunny_P", "");
    set(&env.mods.join("Hat"), "Hat_P", "");
    library::scan(&db, "nte").unwrap();
    crate::paks::sync(&db, "nte", true).unwrap();
    // off in the library while the game still has it
    fs::rename(env.mods.join("Hat"), env.mods.join("DISABLED Hat")).unwrap();
    let (db, env) = new_gachamod(&env, &env.mods.clone());
    assert!(!read_all(&env).iter().any(|s| !s.outside.is_empty()), "nothing to bring in");
    library::scan(&db, "nte").unwrap();
    crate::paks::sync(&db, "nte", true).unwrap();
    assert_eq!(listed(&mods), set_files("Bunny_P"));
    switch(&db, "nte", "Bunny", false);
    crate::paks::sync(&db, "nte", true).unwrap();
    assert!(listed(&mods).is_empty());
    fs::remove_dir_all(&root).unwrap();
}

/// gachamod with its database in a folder, as on a PC: a second one of the same folder is the one before, installed again.
fn installed(root: &Path, env: &Env) -> (Shared, Env) {
    let data = root.join("data");
    fs::create_dir_all(&data).unwrap();
    let db = Db::open(&data.join("gachamod.sqlite")).unwrap();
    games::save_paths(&db, &env.game, &games::GamePaths { game_dir: Some(env.search[1].to_string_lossy().into()), mods_dir: Some(env.mods.to_string_lossy().into()), ..Default::default() }).unwrap();
    let env = env_of(&db, &env.game, &env.mods, env.roaming.clone(), env.search.clone());
    (std::sync::Arc::new(std::sync::Mutex::new(db)), env)
}

/// Uninstalled with the data kept, then installed again. In between the player threw away their copy of one mod: the game has
/// the last one.
#[test]
fn an_uninstall_in_between_leaves_the_last_copies() {
    let sp = |tag: &str| { let (root, _, env) = silver_palace(tag); let at = env.search[1].join("SilverPalace/Mods/SpLocalContent/Content/Paks/WindowsClient"); (root, env, at) };
    let nte = |tag: &str| { let (root, _, env, paks) = everness(tag); (root, env, paks.join("~mods")) };
    for (root, env, at) in [sp("again-sp"), nte("again-nte")] {
        let game = env.game.clone();
        let (db, env) = installed(&root, &env);
        for m in ["Bunny", "Hat", "Coat"] { set(&env.mods.join(m), &format!("{m}_P"), ""); }
        library::scan(&db, &game).unwrap();
        crate::paks::sync(&db, &game, true).unwrap();
        assert_eq!(listed(&at).len(), 9);
        drop(db);

        fs::write(root.join("data/uninstalled"), b"").unwrap();
        fs::remove_dir_all(env.mods.join("Bunny")).unwrap();

        let (db, env) = installed(&root, &env);
        library::scan(&db, &game).unwrap();
        crate::paks::sync(&db, &game, false).unwrap();
        assert_eq!(listed(&at), set_files("Bunny_P"), "{game}: a start without mods leaves what may be the last copy");
        crate::paks::sync(&db, &game, true).unwrap();
        assert_eq!(listed(&at).len(), 9, "{game}");
        assert_eq!(source(&env, "byhand").outside.len(), 1, "it can be brought back in");
        // the library has the others, so their switches still work in the game
        switch(&db, &game, "Hat", false);
        crate::paks::sync(&db, &game, true).unwrap();
        assert_eq!(listed(&at), [set_files("Bunny_P"), set_files("Coat_P")].concat());
        // the note counts once: from now on a mod deleted in Explorer leaves the game as ever
        assert!(!root.join("data/uninstalled").exists());
        fs::remove_dir_all(env.mods.join("Coat")).unwrap();
        library::scan(&db, &game).unwrap();
        crate::paks::sync(&db, &game, true).unwrap();
        assert_eq!(listed(&at), set_files("Bunny_P"));
        drop(db);
        fs::remove_dir_all(&root).unwrap();
    }
}

/// setup finds the lists by this file when gachamod goes (src-setup leave.rs).
#[test]
fn the_uninstaller_is_told_where_the_lists_are() {
    let (root, _, env, paks) = everness("told");
    let told = || fs::read_to_string(root.join("data/in-game-mods.txt")).unwrap_or_default();
    let (db, env) = installed(&root, &env);
    crate::paks::sync(&db, "nte", true).unwrap();
    assert_eq!(told(), "", "nothing is in the game");
    set(&env.mods.join("Bunny"), "Bunny_P", "");
    library::scan(&db, "nte").unwrap();
    for _ in 0..2 { crate::paks::sync(&db, "nte", true).unwrap(); }
    assert_eq!(told().lines().map(PathBuf::from).collect::<Vec<_>>(), [paks.join("~mods/gachamod.json").components().collect::<PathBuf>()]);
    // Aurora came: the mods moved, and the old place may still be on a drive that isn't there
    fs::create_dir_all(paks.join("AuroraMods")).unwrap();
    crate::paks::sync(&db, "nte", true).unwrap();
    assert_eq!(told().lines().filter(|l| Path::new(l).is_file()).count(), 1);
    assert_eq!(told().lines().count(), 2);
    drop(db);
    fs::remove_dir_all(&root).unwrap();
}

/// Two accounts on one PC, each with a gachamod of its own, and one game.
#[test]
fn two_gachamods_share_a_game() {
    let (root, a, env_a, paks) = everness("two");
    let mods = paks.join("~mods");
    set(&env_a.mods.join("Bunny"), "Bunny_P", "");
    let (b, env_b) = new_gachamod(&env_a, &root.join("lib2"));
    set(&env_b.mods.join("Hat"), "Hat_P", "");
    for db in [&a, &b, &a, &b] {
        library::scan(db, "nte").unwrap();
        crate::paks::sync(db, "nte", true).unwrap();
    }
    assert_eq!(listed(&mods), [set_files("Bunny_P"), set_files("Hat_P")].concat());
    switch(&a, "nte", "Bunny", false);
    crate::paks::sync(&a, "nte", true).unwrap();
    assert_eq!(listed(&mods), set_files("Hat_P"), "each still switches its own");
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn mods_this_library_knew_still_leave_the_game() {
    let (root, db, env, paks) = everness("knew");
    let mods = paks.join("~mods");
    for m in ["Bunny", "Hat", "Coat"] { set(&env.mods.join(m), &format!("{m}_P"), ""); }
    library::scan(&db, "nte").unwrap();
    crate::paks::sync(&db, "nte", true).unwrap();
    assert_eq!(listed(&mods).len(), 9);
    switch(&db, "nte", "Bunny", false);
    // deleted in Explorer
    fs::remove_dir_all(env.mods.join("Hat")).unwrap();
    library::scan(&db, "nte").unwrap();
    crate::paks::sync(&db, "nte", true).unwrap();
    assert_eq!(listed(&mods), set_files("Coat_P"));
    let id = library::list(&db.lock().unwrap(), "nte").unwrap().into_iter().find(|m| m.name == "Coat").unwrap().id;
    library::remove(&db.lock().unwrap(), &root.join("data"), "nte", &[id], "removed").unwrap();
    crate::paks::sync(&db, "nte", true).unwrap();
    assert!(listed(&mods).is_empty());
    fs::remove_dir_all(&root).unwrap();
}

/// The Mods folder is on a drive that isn't there, for now or for good.
#[test]
fn the_librarys_drive_is_gone() {
    let (root, db, env, paks) = everness("drive");
    let mods = paks.join("~mods");
    set(&env.mods.join("Bunny"), "Bunny_P", "");
    library::scan(&db, "nte").unwrap();
    crate::paks::sync(&db, "nte", true).unwrap();
    let away = root.join("unplugged");
    fs::rename(&env.mods, &away).unwrap();
    crate::paks::sync(&db, "nte", true).unwrap();
    assert_eq!(listed(&mods), set_files("Bunny_P"));
    assert!(crate::paks::sync(&db, "nte", false).unwrap_err().to_string().contains("plug it in"), "never a start without mods that has them in the game");
    assert_eq!(listed(&mods), set_files("Bunny_P"));

    // another Mods folder, empty
    let pick = |d: &Path| { let d = d.to_string_lossy().into_owned(); let l = db.lock().unwrap(); let p = games::paths(&l, "nte").unwrap(); games::save_paths(&l, "nte", &games::GamePaths { mods_dir: Some(d), ..p }).unwrap(); };
    fs::create_dir_all(root.join("lib2")).unwrap();
    pick(&root.join("lib2"));
    library::scan(&db, "nte").unwrap();
    crate::paks::sync(&db, "nte", true).unwrap();
    assert_eq!(listed(&mods), set_files("Bunny_P"));

    // the drive is back
    fs::rename(&away, &env.mods).unwrap();
    pick(&env.mods);
    library::scan(&db, "nte").unwrap();
    crate::paks::sync(&db, "nte", true).unwrap();
    switch(&db, "nte", "Bunny", false);
    crate::paks::sync(&db, "nte", true).unwrap();
    assert!(listed(&mods).is_empty(), "its switch works again");
    fs::remove_dir_all(&root).unwrap();
}

/// The mod was turned off since the import, so the game's folder doesn't have the player's files anymore.
#[test]
fn undo_puts_the_games_own_mods_back() {
    let (root, db, env, paks) = everness("undo-off");
    let mods = paks.join("~mods");
    set(&mods.join("Bunny"), "Bunny_P", "");
    fs::write(mods.join("Bunny/read me.txt"), "hello").unwrap();
    // off, in a folder of the one that is on
    set(&mods.join("Bunny/Ears"), "Ears_P", ".disabled");
    set(&mods, "HideUID_P", "");
    let before = listed(&mods);
    for off in [false, true] {
        let res = run(&db, &env, source(&env, "byhand"), Mode::Copy).unwrap();
        crate::paks::sync(&db, "nte", true).unwrap();
        for left in ["Bunny/Ears/Ears_P.pak.disabled", "Bunny/Ears/Ears_P.ucas", "Bunny/Ears/Ears_P.utoc", "Bunny/read me.txt"] { assert!(mods.join(left).is_file(), "{left} isn't in the game's way"); }
        if off { for m in ["Bunny", "HideUID_P"] { switch(&db, "nte", m, false); } }
        crate::paks::sync(&db, "nte", true).unwrap();
        assert_eq!(mods.join("HideUID_P.ucas").is_file(), !off);
        undo(&db, &root.join("data"), &res.undo).unwrap();
        crate::paks::sync(&db, "nte", true).unwrap();
        assert_eq!(listed(&mods), before, "off: {off}");
        assert_eq!(fs::read_to_string(mods.join("Bunny/Bunny_P.ucas")).unwrap(), "data of Bunny_P");
        assert!(library::list(&db.lock().unwrap(), "nte").unwrap().is_empty());
        assert!(!mods.join("gachamod.json").exists(), "nothing of gachamod's is left");
    }
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn undo_keeps_a_mod_it_cant_put_back() {
    let (root, db, env, paks) = everness("undo-stuck");
    let mods = paks.join("~mods");
    set(&mods.join("Bunny"), "Bunny_P", "");
    let res = run(&db, &env, source(&env, "byhand"), Mode::Copy).unwrap();
    switch(&db, "nte", "Bunny", false);
    crate::paks::sync(&db, "nte", true).unwrap();
    // something else has its place by now
    let _ = fs::remove_dir(mods.join("Bunny"));
    fs::create_dir_all(&mods).unwrap();
    fs::write(mods.join("Bunny"), "a file").unwrap();
    let notes = undo(&db, &root.join("data"), &res.undo).unwrap();
    assert!(notes.iter().any(|n| n.starts_with("Couldn't move Bunny back: ")), "{notes:?}");
    assert_eq!(library::list(&db.lock().unwrap(), "nte").unwrap().len(), 1, "the library still has it");
    fs::remove_dir_all(&root).unwrap();
}

/// An update gave the copy files of other names, and the mod was turned off since.
#[test]
fn undo_keeps_a_mod_that_was_updated() {
    let (root, db, env, paks) = everness("undo-updated");
    let mods = paks.join("~mods");
    set(&mods.join("Bunny"), "Bunny_P", "");
    let res = run(&db, &env, source(&env, "byhand"), Mode::Copy).unwrap();
    switch(&db, "nte", "Bunny", false);
    crate::paks::sync(&db, "nte", true).unwrap();
    let here = PathBuf::from(&library::list(&db.lock().unwrap(), "nte").unwrap()[0].path);
    for e in ["pak", "utoc", "ucas"] { fs::rename(here.join(format!("Bunny_P.{e}")), here.join(format!("Bunny_v2_P.{e}"))).unwrap(); }
    let notes = undo(&db, &root.join("data"), &res.undo).unwrap();
    assert!(notes.iter().any(|n| n.starts_with("Couldn't move Bunny back: ")), "{notes:?}");
    assert_eq!(library::list(&db.lock().unwrap(), "nte").unwrap().len(), 1, "the library still has it");
    assert!(listed(&mods).is_empty(), "nothing half of it");
    fs::remove_dir_all(&root).unwrap();
}

/// A set that was off in the game's folder stays there as it is, whatever its copy does.
#[test]
fn a_set_that_is_off_in_the_games_folder_stays() {
    let (root, db, env) = silver_palace("sp-off");
    let paks = env.search[1].join("SilverPalace/Mods/SpLocalContent/Content/Paks/WindowsClient");
    set(&paks, "Clarity_99_P", ".disabled");
    set(&paks, "Fix_99_P", "");
    let before = listed(&paks);
    let res = run(&db, &env, source(&env, "byhand"), Mode::Copy).unwrap();
    crate::paks::sync(&db, "sp", true).unwrap();
    assert_eq!(listed(&paks), before);
    switch(&db, "sp", "Clarity_99_P", true);
    crate::paks::sync(&db, "sp", true).unwrap();
    assert!(paks.join("Clarity_99_P.pak").is_file());
    switch(&db, "sp", "Clarity_99_P", false);
    switch(&db, "sp", "Fix_99_P", false);
    crate::paks::sync(&db, "sp", true).unwrap();
    assert_eq!(listed(&paks), ["Clarity_99_P.pak.disabled", "Clarity_99_P.ucas", "Clarity_99_P.utoc"]);
    undo(&db, &root.join("data"), &res.undo).unwrap();
    crate::paks::sync(&db, "sp", true).unwrap();
    assert_eq!(listed(&paks), before);
    fs::remove_dir_all(&root).unwrap();
}

/// Moved in, a mod's folder is the only one there is: nothing in it goes, and Undo gives it back as it was.
#[test]
fn a_moved_mod_keeps_every_file() {
    let (root, db, env) = silver_palace("move");
    let home = root.join("Roaming/Silverium");
    let theirs = home.join("Library");
    let packed = theirs.join("Fix/SilverPalace");
    set(&packed.join("Mods/SpLocalContent/Content/Paks/WindowsClient"), "Fix_99_P", ".disabled");
    for (f, body) in [("Mods/SpLocalContent/Content/Paks/picture.png", "p"), ("read me.txt", "r"), ("Binaries/Win64/Extra.cfg", "x"), ("Binaries/Win64/Extra/notes.txt", "n")] {
        fs::create_dir_all(packed.join(f).parent().unwrap()).unwrap();
        fs::write(packed.join(f), body).unwrap();
    }
    let before = listed(&theirs);
    let res = run(&db, &env, source(&env, "silverium"), Mode::Move).unwrap();
    assert_eq!(res.added.len(), 1, "{:?}", res.notes);
    let here = PathBuf::from(&library::list(&db.lock().unwrap(), "sp").unwrap()[0].path);
    let now = listed(&here);
    for f in ["Fix_99_P.pak", "Fix_99_P.ucas", "Fix_99_P.utoc", "picture.png", "read me.txt", "SilverPalace/Binaries/Win64/Extra.cfg", "SilverPalace/Binaries/Win64/Extra/notes.txt"] { assert!(now.iter().any(|n| n == f), "{f} in {now:?}"); }
    assert!(!here.join("SilverPalace/Mods").exists(), "what is empty goes");
    undo(&db, &root.join("data"), &res.undo).unwrap();
    let after: Vec<String> = listed(&theirs).into_iter().filter(|n| !n.ends_with(crate::model::SIDECAR_FILE)).collect();
    assert_eq!(after, before);
    fs::remove_dir_all(&root).unwrap();
}

/// One with a program is brought into the shape the game needs, so it is copied, and the manager's own folder stays as it was.
#[test]
fn a_moved_mod_with_a_program_is_copied() {
    let (root, db, env) = silver_palace_alone("move-program");
    let theirs = root.join("Roaming/Silverium/Library");
    set(&theirs.join("Fix"), "Fix_99_P", ".disabled");
    fs::create_dir_all(theirs.join("Fix/SilverPalace/Binaries/Win64")).unwrap();
    fs::write(theirs.join("Fix/SilverPalace/Binaries/Win64/Extra.asi"), "x").unwrap();
    let before = listed(&theirs);
    let res = run(&db, &env, source(&env, "silverium"), Mode::Move).unwrap();
    assert_eq!((res.added.len(), listed(&theirs)), (1, before), "{:?}", res.notes);
    let m = library::list(&db.lock().unwrap(), "sp").unwrap().remove(0);
    assert!(m.code && Path::new(&m.path).join("Win64/Extra.asi").is_file() && Path::new(&m.path).join("Fix_99_P.pak").is_file());
    drop(db);
    let _ = fs::remove_dir_all(&root);
}

/// What gachamod put in for Silverium stays in Silverium's folder once gachamod is gone, where the game alone never looks.
#[test]
fn mods_left_in_silveriums_folder_are_offered() {
    let (root, db, env) = silver_palace("left-live");
    db.lock().unwrap().set_setting("sp.silverium", "1").unwrap();
    let live = env.search[1].join("SilverPalace/Binaries/Win64/SilveriumMods");
    set(&env.mods.join("Bunny"), "Bunny_P", "");
    library::scan(&db, "sp").unwrap();
    crate::paks::sync(&db, "sp", true).unwrap();
    // Silverium's own app keeps each mod in a folder there, a copy of the one in its library
    set(&live.join("Knit"), "Knit_P", "");
    let (db, env) = new_gachamod(&env, &root.join("lib2"));
    crate::paks::sync(&db, "sp", true).unwrap();
    let src = source(&env, "byhand");
    assert_eq!(src.outside.iter().map(|o| (o.rel.as_str(), o.on)).collect::<Vec<_>>(), [("Bunny_P", true)]);
    run(&db, &env, src, Mode::Copy).unwrap();
    crate::paks::sync(&db, "sp", true).unwrap();
    assert_eq!(listed(&live), ["Knit/Knit_P.pak", "Knit/Knit_P.ucas", "Knit/Knit_P.utoc"]);
    assert_eq!(listed(&env.search[1].join("SilverPalace/Mods")), set_files("SpLocalContent/Content/Paks/WindowsClient/Bunny_P"));
    fs::remove_dir_all(&root).unwrap();
}

/// With Silverium on, the player's files go from the plugin's folder to Silverium's.
#[test]
fn undo_with_silverium_on() {
    let (root, db, env) = silver_palace("undo-live");
    db.lock().unwrap().set_setting("sp.silverium", "1").unwrap();
    let paks = env.search[1].join("SilverPalace/Mods/SpLocalContent/Content/Paks/WindowsClient");
    set(&paks, "Fix_99_P", "");
    let res = run(&db, &env, source(&env, "byhand"), Mode::Copy).unwrap();
    crate::paks::sync(&db, "sp", true).unwrap();
    assert!(listed(&paks).is_empty());
    undo(&db, &root.join("data"), &res.undo).unwrap();
    crate::paks::sync(&db, "sp", true).unwrap();
    assert_eq!(listed(&paks), set_files("Fix_99_P"));
    assert!(listed(&env.search[1].join("SilverPalace/Binaries")).is_empty());
    fs::remove_dir_all(&root).unwrap();
}
