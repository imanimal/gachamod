//! Somebody who never had a manager (loaders.rs): loaders and Mods folders on a made-up PC, found the way the app does it,
//! brought in and taken back, with nothing in them changed.

use super::*;
use crate::{fixtures, sandbox};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

struct Pc { root: PathBuf, db: Shared }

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
    /// `games` with XXMI's loaders and no mods in them.
    fn new(tag: &str, games: &[&str]) -> Pc {
        let root = tests::temp(tag);
        fixtures::empty(&root).unwrap();
        for g in games { fixtures::build(&root, g, None).unwrap(); }
        fs::create_dir_all(root.join("data")).unwrap();
        let pc = Pc { db: Arc::new(Mutex::new(Db::open(&root.join("data").join("gachamod.sqlite")).unwrap())), root };
        pc.search();
        pc
    }
    fn on<T>(&self, f: impl FnOnce() -> T) -> T { sandbox::with_root(&self.root, f) }
    fn search(&self) { self.on(|| games::apply(&self.db.lock().unwrap(), &games::discover(None)).unwrap()) }
    fn at(&self, rel: &str) -> PathBuf { fixtures::home(&self.root).join(rel) }
    /// A loader that waits for `target`, with these mods (a path in Mods).
    fn loader(&self, rel: &str, target: Option<&str>, mods: &[&str]) -> PathBuf {
        let at = self.at(rel);
        fs::create_dir_all(at.join("Mods")).unwrap();
        fs::write(at.join("d3dx.ini"), format!("; the game\r\n[Loader]\r\n{}\r\nmodule = d3d11.dll\r\n[Include]\r\ninclude_recursive = Mods\r\n", target.map_or(";target = Any.exe".into(), |t| format!("target = {t}")))).unwrap();
        for m in mods { tests::mod_at(&at.join("Mods").join(m)); }
        at
    }
    fn detect(&self, game: &str) -> Result<Vec<OtherManager>> { self.on(|| detect(&self.db, game, None)) }
    /// The folders offered for a game: name and how many mods.
    fn folders(&self, game: &str) -> Vec<(String, u32)> { self.detect(game).unwrap().into_iter().filter(|m| m.folder).map(|m| (m.name, m.outside)).collect() }
    fn bring(&self, game: &str, id: &str) -> MigrateResult { self.on(|| import(&self.db, game, id, &MigrateOptions { mode: Mode::Move, ..Default::default() }).unwrap()) }
    fn library(&self, game: &str) -> Vec<(String, bool)> {
        let mut l: Vec<(String, bool)> = library::list(&self.db.lock().unwrap(), game).unwrap().into_iter().map(|e| (e.name, e.enabled)).collect();
        l.sort();
        l
    }
    /// Every file below the player's own folders.
    fn files(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        walkdir::WalkDir::new(fixtures::home(&self.root)).into_iter().flatten().filter(|e| e.file_type().is_file()).map(|e| (e.path().to_path_buf(), fs::read(e.path()).unwrap())).collect()
    }
}

fn some(list: &[(&str, u32)]) -> Vec<(String, u32)> { list.iter().map(|(n, c)| (n.to_string(), *c)).collect() }
fn mods(list: &[(&str, bool)]) -> Vec<(String, bool)> { list.iter().map(|(n, on)| (n.to_string(), *on)).collect() }

/// The whole of it: which folders are offered, one entry each, and that all of it goes back.
#[test]
fn a_pc_without_a_manager() {
    let pc = Pc::new("loaders", &["gi", "hsr", "zzz", "ww"]);
    let gimi = pc.loader("Desktop/GIMI", Some("GenshinImpact.exe"), &["Furina Summer", "DISABLED Hu Tao Gothic", "ExampleMod"]);
    // the shared files every copy of it has, and the values the game saved
    fs::create_dir_all(gimi.join("Mods/BufferValues")).unwrap();
    fs::write(gimi.join("Mods/BufferValues/HealthBar.ini"), "[Constants]\r\nglobal $x = 1\r\n").unwrap();
    fs::write(gimi.join("d3dx_user.ini"), "[Constants]\r\n$\\mods\\furina summer\\mod.ini\\hat = 2\r\n").unwrap();
    // another one for the same game, with a copy of a mod of the first
    let second = pc.loader("Downloads/GIMI", Some("GenshinImpact.exe"), &["Nahida Dress"]);
    fs::create_dir_all(second.join("Mods/Furina again")).unwrap();
    fs::copy(gimi.join("Mods/Furina Summer/mod.ini"), second.join("Mods/Furina again/mod.ini")).unwrap();
    // two folders down in the Downloads
    pc.loader("Downloads/Unpacked/ZZMI", Some("ZenlessZoneZero.exe"), &["Ellen Joe Maid"]);
    // no mods, a game nobody knows, and one that XXMI looks after
    pc.loader("Desktop/WWMI", Some("Client-Win64-Shipping.exe"), &["Example"]);
    pc.loader("Downloads/Other/GIMI", Some("SomeGame.exe"), &["Body"]);
    let kept = pc.loader("Documents/SRMI", Some("StarRail.exe"), &["Robin Stage"]);
    let config = fixtures::xxmi_root(&pc.root).join(crate::xxmi::CONFIG_FILE);
    let mut cfg = read_json(&config).unwrap();
    cfg["Importers"]["SRMI"]["Importer"]["importer_folder"] = Value::from(kept.to_string_lossy().into_owned());
    fs::write(&config, cfg.to_string()).unwrap();

    assert_eq!(pc.folders("gi"), some(&[("Desktop\\GIMI", 2), ("Downloads\\GIMI", 1)]));
    assert_eq!(pc.folders("zzz"), some(&[("Unpacked\\ZZMI", 1)]));
    assert!(pc.folders("ww").is_empty() && pc.folders("hsr").is_empty());
    let all = pc.detect("gi").unwrap();
    assert_eq!(Path::new(&all[0].place), gimi);
    assert!(all[0].notes.is_empty() && !all[0].running && all[0].id != all[1].id);

    let before = pc.files();
    let first = pc.bring("gi", &all[0].id);
    assert_eq!(first.notes, ["Brought in 2 mods from Desktop\\GIMI"]);
    assert_eq!(pc.library("gi"), mods(&[("Furina Summer", true), ("Hu Tao Gothic", false)]));
    // what the game saved for the mod came along
    let furina = library::list(&pc.db.lock().unwrap(), "gi").unwrap().into_iter().find(|e| e.enabled).unwrap();
    let values = library::saved_vars(&pc.db.lock().unwrap(), "gi", &furina.id).unwrap();
    assert_eq!(values.iter().map(|v| (v.ini.as_str(), v.var.as_str(), v.value.as_str())).collect::<Vec<_>>(), [("mod.ini", "hat", "2")]);
    // it isn't offered twice, and the other one still is
    assert_eq!(pc.folders("gi"), some(&[("Downloads\\GIMI", 1)]));
    let other = pc.bring("gi", &all[1].id);
    assert_eq!(pc.library("gi"), mods(&[("Furina Summer", true), ("Hu Tao Gothic", false), ("Nahida Dress", true)]));
    assert_eq!(pc.files(), before, "nothing of theirs moved or changed");

    for r in [other, first] { assert!(pc.on(|| undo(&pc.db, &pc.root.join("data"), &r.undo).unwrap()).is_empty()); }
    assert!(pc.library("gi").is_empty());
    assert_eq!(pc.files(), before);
    assert_eq!(pc.folders("gi"), some(&[("Desktop\\GIMI", 2), ("Downloads\\GIMI", 1)]), "and they are offered again");
}

/// The first start of somebody without XXMI: the mods show before there is a loader to put them in, under the id they come in with.
#[test]
fn before_the_game_has_a_loader() {
    let pc = Pc::new("loaders-new", &[]);
    fixtures::game(&pc.root, games::def("gi").unwrap(), fixtures::Via::HoYoPlay).unwrap();
    pc.search();
    pc.loader("Downloads/3dmigoto-GIMI-for-playing-mods", None, &["Furina Summer", "RabbitFX"]);
    fs::rename(pc.at("Downloads/3dmigoto-GIMI-for-playing-mods/Mods/RabbitFX/mod.ini"), pc.at("Downloads/3dmigoto-GIMI-for-playing-mods/Mods/RabbitFX/RabbitFX.ini")).unwrap();
    let there = pc.detect("gi").unwrap();
    assert_eq!(there.iter().map(|m| (m.name.as_str(), m.outside, m.folder)).collect::<Vec<_>>(), [("Downloads\\3dmigoto-GIMI-for-playing-mods", 1, true)]);
    // nothing for this one: what it lacks is said like before
    assert!(matches!(pc.detect("zzz"), Err(Error::NotSetUp(_))));
    assert!(matches!(pc.on(|| import(&pc.db, "gi", &there[0].id, &Default::default())), Err(Error::NotSetUp(_))));
    fixtures::build(&pc.root, "gi", None).unwrap();
    pc.search();
    assert!(pc.bring("gi", &there[0].id).added.len() >= 1);
}

/// Folders nobody would find by looking into the Downloads: a program that ran once, a shortcut, the game's own folder, and a
/// loader that is open.
#[test]
fn found_by_what_points_at_them() {
    let pc = Pc::new("loaders-ran", &["gi", "hsr", "zzz", "ww"]);
    let ran = pc.loader("a/b/c/d/WWMI", Some("Client-Win64-Shipping.exe"), &["Jinhsi Festival"]);
    crate::registry::make(&pc.root, crate::registry::Hive::User, games::RAN, &[(&format!("{}.FriendlyAppName", ran.join("WWMI Loader.exe").display()), "WWMI")]).unwrap();
    assert_eq!(pc.folders("ww"), some(&[("d\\WWMI", 1)]));

    let game = fixtures::game_dir(&pc.root, games::def("gi").unwrap());
    fs::write(game.join("d3dx.ini"), "[Loader]\r\n").unwrap();
    fs::write(game.join("d3d11.dll"), "").unwrap();
    tests::mod_at(&game.join("Mods/Furina Summer"));
    let there = pc.detect("gi").unwrap();
    assert_eq!((there.len(), there[0].outside), (1, 1));
    assert!(there[0].notes[0].starts_with("This loader also starts with the game by itself"), "{:?}", there[0].notes);

    #[cfg(windows)]
    {
        let deep = pc.loader("a/b/c/d/SRMI", Some("StarRail.exe"), &["Robin Stage"]);
        let exe = deep.join("3DMigoto Loader.exe");
        // a program that stays open for a moment stands in for it
        fs::copy(Path::new(&std::env::var_os("SystemRoot").unwrap()).join("System32").join("PING.EXE"), &exe).unwrap();
        crate::shortcuts::write_link(&pc.at("Desktop/Star Rail mods.lnk"), &exe, "", &deep, &exe, "").unwrap();
        assert_eq!(pc.folders("hsr"), some(&[("d\\SRMI", 1)]));
        let mut open = std::process::Command::new(&exe).args(["-n", "60", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        launch::TEST_PROCS.with(|t| *t.borrow_mut() = Some(vec![launch::Proc { pid: open.id(), name: "3DMigoto Loader.exe".into() }]));
        let there = pc.detect("hsr");
        launch::TEST_PROCS.with(|t| *t.borrow_mut() = None);
        let _ = open.kill();
        let _ = open.wait();
        assert_eq!(there.unwrap()[0].notes, ["3DMigoto Loader is open and would load the mods a second time. Close it before you play"]);
    }
}

/// One nothing points at comes in once the player picks its folder, or the Mods folder in it.
#[test]
fn a_picked_folder() {
    let pc = Pc::new("loaders-picked", &["gi"]);
    let at = pc.loader("a/b/c/d/e/GIMI", Some("GenshinImpact.exe"), &["Furina Summer"]);
    assert!(pc.folders("gi").is_empty());
    for p in [at.clone(), at.join("Mods"), pc.at("a/b/c/d")] {
        let there = pc.on(|| detect(&pc.db, "gi", Some(&p.to_string_lossy())).unwrap());
        assert_eq!(there.iter().map(|m| (m.name.as_str(), m.outside)).collect::<Vec<_>>(), [("e\\GIMI", 1)], "{}", p.display());
    }
}

/// A Mods folder with no loader beside it counts when its name or the folder around it says which game it is for.
#[test]
fn mods_folders_without_a_loader() {
    let pc = Pc::new("loose", &["gi", "hsr", "zzz"]);
    for m in ["Desktop/Genshin Impact/Mods/Furina Summer", "Downloads/ZZZ Mods/Ellen Joe Maid", "Downloads/ZZZ Mods/DISABLED Jane Doe Coat", "Desktop/Mods/Body", "Documents/Cool Mods/Head"] { tests::mod_at(&pc.at(m)); }
    // a loader kept in one is what's offered
    pc.loader("Documents/Star Rail Mods/SRMI", Some("StarRail.exe"), &["Robin Stage"]);
    assert_eq!(pc.folders("gi"), some(&[("Genshin Impact\\Mods", 1)]));
    assert_eq!(pc.folders("zzz"), some(&[("Downloads\\ZZZ Mods", 2)]));
    assert_eq!(pc.folders("hsr"), some(&[("Star Rail Mods\\SRMI", 1)]));
    let (gi, zzz) = (pc.detect("gi").unwrap(), pc.detect("zzz").unwrap());
    assert_eq!(gi[0].notes, ["Nothing loads the mods in this folder now, so they come in off"]);
    assert!(zzz[0].notes.is_empty());
    pc.bring("gi", &gi[0].id);
    pc.bring("zzz", &zzz[0].id);
    assert_eq!(pc.library("gi"), mods(&[("Furina Summer", false)]));
    assert_eq!(pc.library("zzz"), mods(&[("Ellen Joe Maid", true), ("Jane Doe Coat", false)]));
}

/// The 3DMigoto inside another manager's folder is that manager's.
#[test]
fn a_managers_own_loader_stays_its() {
    for (key, own) in [("d3dxsm", "work"), ("acgcag", "3dmigoto")] {
        let pc = Pc::new("loaders-theirs", &[]);
        fixtures::build(&pc.root, "gi", Some(key)).unwrap();
        pc.search();
        let at = walkdir::WalkDir::new(fixtures::home(&pc.root)).into_iter().flatten().find(|e| e.file_name() == own && e.path().join("Mods").is_dir()).unwrap().into_path();
        fs::write(at.join("d3dx.ini"), "[Loader]\r\ntarget = GenshinImpact.exe\r\n").unwrap();
        crate::registry::make(&pc.root, crate::registry::Hive::User, games::RAN, &[(&format!("{}.FriendlyAppName", at.join("3DMigoto Loader.exe").display()), "")]).unwrap();
        let there = pc.detect("gi").unwrap();
        assert_eq!(there.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), [key]);
    }
}

/// The game each d3dx.ini and folder name stands for.
#[test]
fn which_game_a_folder_is_for() {
    let pc = Pc::new("loaders-which", &[]);
    let of = |rel: &str, target: Option<&str>| { let d = pc.loader(rel, target, &[]); loaders::game_of(&d, &fs::read_to_string(d.join("d3dx.ini")).unwrap()).map(|g| g.id) };
    assert_eq!(of("GIMI", Some(r#""C:\Games\ZenlessZoneZero.exe""#)), Some("zzz"));
    assert_eq!(of("GIMI", Some("P5X.exe")), Some("p5x"));
    assert_eq!(of("GIMI", Some("Any.exe")), None);
    assert_eq!((of("x/HIMI", None), of("3dmigoto", None), of("EFMI-Package v1", None)), (Some("hi3"), None, Some("ef")));
    let names = ["ZZZ Mods", "HSR mods", "Genshin Impact Game/Mods", "GIMI/Mods", "gi/Mods", "Mods", "Stella/Mods", "Stella Sora/Mods", "My ZZZ Mods"];
    assert_eq!(names.map(|n| loaders::named(&pc.at("x").join(n)).map(|g| g.id)), [Some("zzz"), Some("hsr"), Some("gi"), Some("gi"), None, None, None, Some("ss"), None]);
}
