use super::*;
use gacha_core::db::{Db, Shared};
use gacha_core::{games, library, paks};
use std::fs;
use std::process::Command;
use std::sync::{Arc, Mutex};

type Photo = BTreeMap<String, Vec<u8>>;

/// A PC with both games, gachamod's data folders, and nothing of the real ones.
struct Pc { root: tempfile::TempDir }

impl Pc {
    fn new() -> Pc {
        let pc = Pc { root: tempfile::tempdir().unwrap() };
        for f in ["Games/Silver Palace/SilverPalaceClient.exe", "Games/Silver Palace/SilverPalace/Content/Paks/game.txt", "Games/NTE/NTEGlobalLauncher.exe",
            "Games/NTE/Client/WindowsNoEditor/HT/Binaries/Win64/HTGame.exe", "Games/NTE/Client/WindowsNoEditor/HT/Content/Paks/game.txt", "Roaming/look.json", "Local/EBWebView/x"] { pc.write(f, "the game's"); }
        pc
    }
    fn at(&self, rel: &str) -> PathBuf { self.root.path().join(rel).components().collect() }
    fn write(&self, rel: &str, text: &str) { let p = self.at(rel); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, text).unwrap(); }
    fn data(&self) -> [PathBuf; 2] { [self.at("Roaming"), self.at("Local")] }
    fn library(&self, game: &str) -> PathBuf { self.at(if game == "sp" { "Roaming/Silver Palace/Mods" } else { "Roaming/Neverness to Everness/Mods" }) }
    /// Where the game loads its mods from.
    fn in_game(&self, game: &str) -> PathBuf { self.at(if game == "sp" { "Games/Silver Palace/SilverPalace/Mods/SpLocalContent/Content/Paks/WindowsClient" } else { "Games/NTE/Client/WindowsNoEditor/HT/Content/Paks/~mods" }) }
    fn set(&self, dir: &Path, stem: &str) {
        fs::create_dir_all(dir).unwrap();
        for e in ["pak", "utoc", "ucas"] { fs::write(dir.join(format!("{stem}.{e}")), format!("{e} of {stem}")).unwrap(); }
    }

    /// gachamod is installed and started: with the data that's there, or none.
    fn install(&self) -> Shared {
        fs::create_dir_all(self.at("Roaming")).unwrap();
        let db = Db::open(&self.at("Roaming/gachamod.sqlite")).unwrap();
        for (id, dir) in [("sp", "Games/Silver Palace"), ("nte", "Games/NTE")] {
            // no Mods folder is named, so gachamod keeps the mods in its own data
            games::save_paths(&db, id, &games::GamePaths { game_dir: Some(self.at(dir).to_string_lossy().into()), ..Default::default() }).unwrap();
            assert_eq!(games::paths(&db, id).unwrap().mods_dir.map(PathBuf::from), Some(self.library(id)));
        }
        let db = Arc::new(Mutex::new(db));
        self.start(&db);
        db
    }
    /// Look through the mods and bring the games in step. A game's folder that can't be written is no reason to stop.
    fn start(&self, db: &Shared) { for g in ["sp", "nte"] { library::scan(db, g).unwrap(); let _ = paks::sync(db, g, true); } }
    /// The steps of `jobs::uninstall` that touch the data and the games. The folders that go are deleted here rather than put in
    /// this PC's Recycle Bin.
    fn uninstall(&self, delete_data: bool, take_mods: bool) -> Result<(), String> {
        let data = self.data();
        let going = if delete_data { goes(&data).unwrap() } else { Vec::new() };
        if take_mods { can_take_out(&data, &going)?; }
        leave_note(&data);
        if take_mods { take_out(&data, &going)?; }
        if delete_data { for p in goes(&data).unwrap() { if p.is_dir() { fs::remove_dir_all(p).unwrap() } else { fs::remove_file(p).unwrap() } } }
        Ok(())
    }
    /// Every mod's files below a folder, with what is in them.
    fn mods(&self, dir: &Path) -> Photo { photo(dir).into_iter().filter(|(n, _)| is_part(n)).collect() }
    fn both(&self) -> Vec<Photo> { ["sp", "nte"].iter().flat_map(|g| [self.mods(&self.library(g)), self.mods(&self.in_game(g))]).collect() }
    fn switch(&self, db: &Shared, game: &str, name: &str, on: bool) {
        { let d = db.lock().unwrap(); let id = library::list(&d, game).unwrap().into_iter().find(|m| m.name == name).unwrap().id; library::set_enabled(&d, game, &[id], on).unwrap(); }
        paks::sync(db, game, true).unwrap();
    }
}

/// Every file and folder below `dir`.
fn photo(dir: &Path) -> Photo {
    fn go(dir: &Path, name: &str, out: &mut Photo) {
        for e in fs::read_dir(dir).into_iter().flatten().flatten() {
            let n = format!("{name}{}", e.file_name().to_string_lossy());
            if e.path().is_dir() { out.insert(format!("{n}/"), Vec::new()); go(&e.path(), &format!("{n}/"), out); } else { out.insert(n, fs::read(e.path()).unwrap()); }
        }
    }
    let mut out = Photo::new();
    go(dir, "", &mut out);
    out
}
fn names(p: &Photo) -> Vec<&str> { p.keys().map(String::as_str).collect() }
const BUNNY: [&str; 3] = ["Bunny_P.pak", "Bunny_P.ucas", "Bunny_P.utoc"];

/// Two mods on and one off in each game.
fn with_mods() -> (Pc, Shared) {
    let pc = Pc::new();
    for g in ["sp", "nte"] { for (dir, stem) in [("Bunny", "Bunny_P"), ("Hat", "Hat_P"), ("DISABLED Coat", "Coat_P")] { pc.set(&pc.library(g).join(dir), stem); } }
    let db = pc.install();
    for g in ["sp", "nte"] { assert_eq!(pc.mods(&pc.in_game(g)).len(), 6, "{g}"); }
    (pc, db)
}

/// What the library put over a game's files comes out by its own list, and the game's come back.
#[test]
fn a_games_own_files_come_back() {
    let pc = Pc::new();
    let db = pc.install();
    let cursor = "Games/WW/Client/Content/Aki/Cursor/CursorHi.png";
    for f in ["Games/WW/Wuthering Waves.exe", cursor, "WWMI/d3dx.ini"] { pc.write(f, "the game's"); }
    pc.write("WWMI/Mods/Red/.gachamod.json", r#"{"id":"red","name":"Red","goes":"files"}"#);
    pc.write("WWMI/Mods/Red/game/Client/Content/Aki/Cursor/CursorHi.png", "red");
    let text = |rel: &str| Some(pc.at(rel).to_string_lossy().into_owned());
    games::save_paths(&db.lock().unwrap(), "ww", &games::GamePaths { game_dir: text("Games/WW"), importer_dir: text("WWMI"), mods_dir: text("WWMI/Mods"), ..Default::default() }).unwrap();
    let before = photo(&pc.at("Games/WW"));
    library::scan(&db, "ww").unwrap();
    gacha_core::placed::sync(&db, "ww", true).unwrap();
    assert_eq!(fs::read_to_string(pc.at(cursor)).unwrap(), "red");
    drop(db);
    for d in pc.data() { assert!(crate::placed::take_out_all(&d).is_empty()); }
    assert_eq!(photo(&pc.at("Games/WW")), before);
}

#[test]
fn uninstalling_and_installing_again_loses_no_mod() {
    for delete_data in [false, true] {
        let (pc, db) = with_mods();
        for f in ["trash/sp/1/Old/old.pak", "originals/sp/x/mod.ini", "downloads/nte/a.zip", "backups/1/a.ini"] { pc.write(&format!("Roaming/{f}"), "x"); }
        drop(db);
        let before = pc.both();
        // twice round, since the second gachamod finds what the first one left
        for round in 0..2 {
            pc.uninstall(delete_data, false).unwrap();
            assert_eq!(pc.both(), before, "delete data {delete_data}, round {round}: uninstalled");
            assert_eq!(pc.at("Roaming/gachamod.sqlite").exists(), !delete_data);
            assert!(!delete_data || photo(&pc.at("Roaming")).keys().all(|n| n.starts_with("Silver Palace") || n.starts_with("Neverness to Everness")) && !pc.at("Local").exists(), "only the mods are left");
            let db = pc.install();
            assert_eq!(pc.both(), before, "delete data {delete_data}, round {round}: installed again");
            // the mods are this gachamod's: their switches work in the game, and none is offered as somebody else's
            for g in ["sp", "nte"] {
                pc.switch(&db, g, "Bunny", false);
                assert_eq!(pc.mods(&pc.in_game(g)).len(), 3, "{g}");
                assert_eq!(pc.mods(&pc.library(g)).len(), 9, "{g}");
                pc.switch(&db, g, "Bunny", true);
            }
            assert_eq!(pc.both(), before);
        }
    }
}

#[test]
fn a_mod_only_the_game_has_is_never_taken_out() {
    for take_mods in [false, true] {
        let (pc, db) = with_mods();
        drop(db);
        // the player's copy of one goes before the uninstall, and of another one after it
        for g in ["sp", "nte"] { fs::remove_dir_all(pc.library(g).join("Bunny")).unwrap(); }
        pc.uninstall(false, take_mods).unwrap();
        for g in ["sp", "nte"] {
            assert_eq!(pc.mods(&pc.in_game(g)).len(), if take_mods { 3 } else { 6 }, "{g}");
            fs::remove_dir_all(pc.library(g).join("Hat")).unwrap();
        }
        let before = pc.both();
        let _db = pc.install();
        assert_eq!(pc.both(), before, "take mods {take_mods}");
        assert!(BUNNY.iter().all(|f| pc.in_game("sp").join(f).is_file() && pc.in_game("nte").join(f).is_file()));
    }
}

#[test]
fn the_games_are_as_they_were_when_the_mods_come_out_too() {
    for delete_data in [false, true] {
        let pc = Pc::new();
        let games = photo(&pc.at("Games"));
        for g in ["sp", "nte"] { pc.set(&pc.library(g).join("Bunny"), "Bunny_P"); }
        // one came without a .pak: gachamod adds an empty one in the game
        fs::remove_file(pc.library("sp").join("Bunny/Bunny_P.pak")).unwrap();
        let db = pc.install();
        assert_ne!(photo(&pc.at("Games")), games);
        drop(db);
        assert_eq!(in_games(&pc.data(), &[]), ["sp", "nte"]);
        let mods = [pc.mods(&pc.library("sp")), pc.mods(&pc.library("nte"))];
        pc.uninstall(delete_data, true).unwrap();
        assert_eq!(names(&photo(&pc.at("Games"))), names(&games));
        assert_eq!([pc.mods(&pc.library("sp")), pc.mods(&pc.library("nte"))], mods, "gachamod's own copies stay");
        assert!(in_games(&pc.data(), &[]).is_empty(), "the page doesn't ask again");
        let _db = pc.install();
        assert_eq!(names(&pc.mods(&pc.in_game("nte"))), BUNNY, "they go in again with the next gachamod");
    }
}

#[test]
fn what_the_player_put_into_the_game_stays() {
    let (pc, db) = with_mods();
    drop(db);
    let at = pc.in_game("nte");
    pc.set(&at, "Mine_P");
    // and one of gachamod's was replaced by hand since
    fs::write(at.join("Hat_P.ucas"), "a newer one").unwrap();
    pc.uninstall(true, true).unwrap();
    assert_eq!(names(&pc.mods(&at)), ["Hat_P.pak", "Hat_P.ucas", "Hat_P.utoc", "Mine_P.pak", "Mine_P.ucas", "Mine_P.utoc"]);
}

#[test]
fn a_running_game_keeps_its_mods_and_says_so() {
    let (pc, db) = with_mods();
    drop(db);
    let (data, games) = (photo(&pc.at("Roaming")), photo(&pc.at("Games")));
    // the way a game has them open: others can read
    let used = OpenOptions::new().read(true).share_mode(1).open(pc.in_game("nte").join("Hat_P.ucas")).unwrap();
    let why = pc.uninstall(true, true).unwrap_err();
    assert!(why.starts_with("Neverness to Everness is open"), "{why}");
    assert_eq!((photo(&pc.at("Roaming")), photo(&pc.at("Games"))), (data, games), "nothing was done yet, in neither game");
    // without the mods an uninstall doesn't mind, and neither does the next gachamod
    let before = pc.both();
    pc.uninstall(true, false).unwrap();
    let db = pc.install();
    assert_eq!(pc.both(), before);
    drop((used, db));
    pc.uninstall(false, true).unwrap();
    assert!(!pc.in_game("nte").exists() && !pc.in_game("sp").exists());
}

#[test]
fn a_folder_that_cant_be_written_loses_nothing() {
    for delete_data in [false, true] {
        let (pc, db) = with_mods();
        drop(db);
        let at = pc.in_game("sp");
        let home = at.ancestors().nth(3).unwrap().to_path_buf();
        let rights = |args: &[&str]| { let _one = crate::sys::tests::starts(); assert!(Command::new("icacls").arg(&home).args(args).output().unwrap().status.success()); };
        rights(&["/deny", "*S-1-1-0:(OI)(CI)(DE,DC,WD,AD,WA,WEA)"]);
        assert!(fs::write(home.join("x"), b"x").is_err() && fs::remove_file(at.join("Bunny_P.pak")).is_err(), "it really can't");
        let before = pc.both();
        let why = pc.uninstall(delete_data, true).unwrap_err();
        assert!(why.contains("Silver Palace") && why.contains("can't be changed"), "{why}");
        assert_eq!(pc.both(), before);
        pc.uninstall(delete_data, false).unwrap();
        // the player throws their copy of one away. The list in the game's folder is still the old one
        rights(&["/remove:d", "*S-1-1-0"]);
        fs::remove_dir_all(pc.library("sp").join("Bunny")).unwrap();
        let before = pc.both();
        rights(&["/deny", "*S-1-1-0:(OI)(CI)(DE,DC,WD,AD,WA,WEA)"]);
        let db = pc.install();
        assert_eq!(pc.both(), before);
        rights(&["/remove:d", "*S-1-1-0"]);
        pc.start(&db);
        assert_eq!(pc.both(), before, "delete data {delete_data}: also once it can be written again");
    }
}

#[test]
fn deleting_the_data_names_and_spares_the_mods() {
    let pc = Pc::new();
    for f in ["gachamod.sqlite", "trash/a", "originals/a", "Silver Palace/About this folder.txt", "Neverness to Everness/Mods/Bunny/a.pak"] { pc.write(&format!("Roaming/{f}"), "x"); }
    fs::create_dir_all(pc.library("sp")).unwrap();
    assert_eq!(own_mods(&pc.data()), [OwnMods { game: "Neverness to Everness".into(), path: pc.library("nte") }], "an empty one isn't worth a word");
    let mut left: Vec<String> = goes(&pc.data()).unwrap().iter().map(|p| p.strip_prefix(pc.root.path()).unwrap().to_string_lossy().replace('\\', "/")).collect();
    left.sort();
    assert_eq!(left, ["Local", "Roaming/Silver Palace", "Roaming/gachamod.sqlite", "Roaming/look.json", "Roaming/originals", "Roaming/trash"]);
    // no mods in there: the folders go whole, as one thing each in the Recycle Bin
    fs::remove_dir_all(pc.at("Roaming/Neverness to Everness")).unwrap();
    assert_eq!(goes(&pc.data()).unwrap(), pc.data());
}

#[test]
fn reshade_stays_while_xxmi_loads_it() {
    let pc = Pc::new();
    let dll = "Roaming/graphics/gi/d3d11_reshade.dll";
    let xxmi = |list: &Path| pc.write("XXMI Launcher/XXMI Launcher Config.json", &serde_json::json!({ "Importers": { "GIMI": { "Importer": { "extra_libraries": list } } } }).to_string());
    for f in ["gachamod.sqlite", "graphics/gi/ReShade.ini", "graphics/reshade/ReShade64.dll"] { pc.write(&format!("Roaming/{f}"), "x"); }
    assert_eq!(goes(&pc.data()).unwrap(), pc.data(), "never made for XXMI");
    pc.write(dll, "x");
    assert_eq!(reshade_for_xxmi(&pc.data()), Some(pc.at("Roaming/graphics")), "XXMI is somewhere else");
    xxmi(Path::new(""));
    assert_eq!(goes(&pc.data()).unwrap(), pc.data(), "not on its list");
    xxmi(&pc.at(dll));
    pc.uninstall(true, false).unwrap();
    assert!(pc.at(dll).is_file() && pc.at("Roaming/graphics/gi/ReShade.ini").is_file() && !pc.at("Roaming/gachamod.sqlite").exists());
}

#[test]
fn a_mods_folder_picked_inside_the_data_stays_too() {
    let pc = Pc::new();
    let mine = pc.at("Roaming/my skins/all");
    pc.set(&mine.join("Bunny"), "Bunny_P");
    let db = Db::open(&pc.at("Roaming/gachamod.sqlite")).unwrap();
    games::save_paths(&db, "sp", &games::GamePaths { game_dir: Some(pc.at("Games/Silver Palace").to_string_lossy().into()), mods_dir: Some(mine.to_string_lossy().into()), ..Default::default() }).unwrap();
    let db = Arc::new(Mutex::new(db));
    library::scan(&db, "sp").unwrap();
    paks::sync(&db, "sp", true).unwrap();
    drop(db);
    assert_eq!(own_mods(&pc.data()), [OwnMods { game: "Silver Palace".into(), path: mine.clone() }]);
    pc.uninstall(true, false).unwrap();
    assert_eq!(pc.mods(&mine).len(), 3);
}

/// The note and the lists lie where any program can write, and setup may run as administrator.
#[test]
fn a_made_up_list_reaches_nothing_else() {
    let pc = Pc::new();
    let of = |s: &str| Place::of_list(Path::new(s)).map(|p| (p.kind, p.dir));
    for no in [r"C:\Windows\gachamod.json", r"C:\Game\Content\Paks\gachamod.json", r"C:\Game\Content\Paks\~mods\other.json", r"\\server\x\Content\Paks\~mods\gachamod.json", r"\\?\C:\Content\Paks\~mods\gachamod.json",
        r"Content\Paks\~mods\gachamod.json", r"C:\a\..\Content\Paks\~mods\gachamod.json", r"C:Content\Paks\~mods\gachamod.json", ""] { assert_eq!(of(no), None, "{no}"); }
    assert_eq!(of(r"D:\G\Mods\SpLocalContent\gachamod.json"), Some((Kind::Plugin, PathBuf::from(r"D:\G\Mods\SpLocalContent\Content\Paks\WindowsClient"))));
    assert_eq!(of(r"D:\G\Binaries\Win64\SilveriumMods\gachamod.json"), Some((Kind::Silverium, PathBuf::from(r"D:\G\Binaries\Win64\SilveriumMods"))));

    // a list that names files elsewhere, of another kind, or that nobody has a copy of
    let (at, theirs) = (pc.in_game("nte"), pc.at("theirs"));
    pc.set(&at, "Theirs_P");
    pc.set(&theirs, "Theirs_P");
    pc.write("theirs/keep.txt", "keep");
    let stamp_of = |p: &Path| { let s = stamp(&fs::metadata(p).unwrap()); serde_json::json!({ "len": s.len, "time": s.time }) };
    let list = |mods: &Path| serde_json::json!({ "by": { "id": "x", "mods": mods }, "made": ["../../..", "Content", "Content/Paks"], "files": {
        "Theirs_P.pak": stamp_of(&at.join("Theirs_P.pak")), "../../../../../../../../theirs/Theirs_P.pak": stamp_of(&theirs.join("Theirs_P.pak")), "keep.txt": stamp_of(&theirs.join("keep.txt")) } }).to_string();
    fs::write(pc.at("Roaming").join(LISTS), format!("{}\r\n{}\r\n", at.join(LIST).display(), at.join(LIST).display())).unwrap();
    // the game's folder itself is no library: that would be the same file twice, also by another way to it
    let link = pc.at("link");
    { let _one = crate::sys::tests::starts(); assert!(Command::new("cmd").args(["/d", "/c", "mklink", "/J"]).arg(&link).arg(&at).output().unwrap().status.success()); }
    for mods in [pc.at("nowhere"), at.clone(), at.parent().unwrap().to_path_buf(), link.clone()] {
        fs::write(at.join(LIST), list(&mods)).unwrap();
        let before = photo(pc.root.path());
        assert!(in_games(&pc.data(), &[]).is_empty(), "{}", mods.display());
        take_out(&pc.data(), &[]).unwrap();
        assert_eq!(photo(pc.root.path()), before);
    }
    fs::remove_dir(&link).unwrap();
    // a copy that is about to go with the data is none
    pc.set(&pc.at("Roaming/trash/x"), "Theirs_P");
    let copy = pc.at("Roaming/trash/x/Theirs_P.pak");
    fs::File::options().write(true).open(&copy).unwrap().set_modified(fs::metadata(at.join("Theirs_P.pak")).unwrap().modified().unwrap()).unwrap();
    fs::write(at.join(LIST), list(&pc.at("Roaming/trash"))).unwrap();
    assert_eq!(in_games(&pc.data(), &[]), ["nte"]);
    assert!(in_games(&pc.data(), &[pc.at("Roaming/trash")]).is_empty());
}
