use super::guard::{Item, List, Took};
use super::place::{loader_out, plan};
use super::*;
use std::fs;
use std::io::Write;
use std::sync::Arc;

/// "Silver Palace" or "Neverness to Everness" as far as gachamod looks at it, a library and a data folder.
struct World { root: tempfile::TempDir, db: Shared, game: &'static str }
impl World {
    fn new(game: &'static str) -> World {
        let root = tempfile::tempdir().unwrap();
        let (top, project, exe) = if game == "sp" { ("Silver Palace", "SilverPalace", "SilverPalaceClient-Win64-Shipping.exe") } else { ("Neverness To Everness", "Client/WindowsNoEditor/HT", "HTGame.exe") };
        let top = root.path().join(top);
        let win = top.join(project).join("Binaries").join("Win64");
        for d in [&win, &top.join(project).join("Content").join("Paks"), &root.path().join("lib"), &root.path().join("data")] { fs::create_dir_all(d).unwrap(); }
        fs::write(win.join(exe), "game").unwrap();
        fs::write(top.join(if game == "sp" { "SilverPalaceClient.exe" } else { "NTEGlobalLauncher.exe" }), "").unwrap();
        let db = Db::open(&root.path().join("data").join("gachamod.sqlite")).unwrap();
        crate::games::save_paths(&db, game, &crate::games::GamePaths { game_dir: Some(top.to_string_lossy().into()), mods_dir: Some(root.path().join("lib").to_string_lossy().into()), ..Default::default() }).unwrap();
        let w = World { root, db: Arc::new(Mutex::new(db)), game };
        w.loaders();
        w
    }
    /// Stand-ins for the two loaders, where a download leaves them.
    fn loaders(&self) {
        self.file("data/nte-loader/loader.dll", [b"stand-in".as_slice(), &asi_mark(), &wide("\\*.cxx")].concat());
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (n, b) in [("dwmapi.dll", "proxy"), ("ue4ss/UE4SS.dll", "ue4ss"), ("ue4ss/LICENSE", "MIT"), ("ue4ss/UE4SS-settings.ini", "[Hooks]\nHookProcessInternal = 1\nHookBeginPlay  = 1\nHookEngineTick = 1\n; Hook\n"),
            ("ue4ss/Mods/shared/UEHelpers/UEHelpers.lua", "help"), ("ue4ss/Mods/ConsoleEnablerMod/Scripts/main.lua", "console"), ("ue4ss/Mods/mods.txt", "ConsoleEnablerMod : 1"), ("ue4ss/UE4SS_SDK_Backends/UE4SS.json", "{}")] {
            z.start_file(n, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b.as_bytes()).unwrap();
        }
        z.set_comment("stand-in");
        self.file("data/programs/UE4SS.zip", z.finish().unwrap().into_inner());
    }
    fn at(&self, rel: &str) -> PathBuf { rel.split('/').fold(self.root.path().to_path_buf(), |p, c| p.join(c)) }
    fn file(&self, rel: &str, b: impl AsRef<[u8]>) -> PathBuf { let p = self.at(rel); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(&p, b).unwrap(); p }
    fn data(&self) -> PathBuf { self.at("data") }
    fn win(&self) -> PathBuf { self.at(if self.game == "sp" { "Silver Palace/SilverPalace/Binaries/Win64" } else { "Neverness To Everness/Client/WindowsNoEditor/HT/Binaries/Win64" }) }
    /// What lies beside the exe, without the exe and gachamod's list.
    fn there(&self) -> Vec<String> {
        let w = self.win();
        let mut v: Vec<String> = walkdir::WalkDir::new(&w).into_iter().flatten().filter(|e| e.file_type().is_file()).map(|e| super::super::rel_name(&w, e.path())).filter(|n| !n.ends_with(".exe") && n != guard::LIST).collect();
        v.sort();
        v
    }
    fn unpacked(&self, name: &str, files: &[(&str, &str)]) -> PathBuf {
        for (n, b) in files { self.file(&format!("downloads/{name}/{n}"), b); }
        self.at(&format!("downloads/{name}"))
    }
    /// Install these files as a mod and turn it on. Its id.
    fn install(&self, name: &str, files: &[(&str, &str)]) -> String {
        let dir = self.unpacked(name, files);
        let o = crate::install::install_local(&self.db, &self.data(), self.game, &[dir.clone()], &[]).unwrap();
        fs::remove_dir_all(dir).unwrap();
        assert_eq!(o.installed.len(), 1, "{o:?}");
        let id = o.installed[0].id.clone();
        self.on(&id, true);
        id
    }
    fn on(&self, id: &str, on: bool) { crate::library::set_enabled(&self.db.lock().unwrap(), self.game, &[id.to_string()], on).unwrap(); }
    fn sync(&self) -> super::super::Synced { super::super::sync(&self.db, self.game, true).unwrap() }
    fn dir(&self, id: &str) -> PathBuf { crate::library::mod_path(&self.db.lock().unwrap(), self.game, id).unwrap() }
    /// The player's yes to the loaders, once for the game.
    fn yes(&self) { set(&self.db, self.game, true).unwrap(); }
    /// `code::state` is by game, and tests run side by side: this one looks for itself.
    fn state(&self) -> State { plan(&super::super::job(&self.db.lock().unwrap(), self.game, true).unwrap().unwrap().code).state }
    fn update(&self, id: &str, name: &str, files: &[(&str, &str)]) {
        let new = self.unpacked("new", files);
        let staging = crate::install::stage_any(&self.data(), &new).unwrap();
        let meta = crate::install::InstallMeta { name: Some(name.into()), replaces: Some(id.into()), ..Default::default() };
        crate::install::place(&self.db, &self.data(), self.game, &staging, &meta, &[]).unwrap();
        fs::remove_dir_all(new).unwrap();
        self.sync();
    }
}
fn wide(s: &str) -> Vec<u8> { s.encode_utf16().flat_map(u16::to_le_bytes).collect() }
fn asi_mark() -> Vec<u8> { wide("Ultimate ASI Loader") }

const LOCK: &[(&str, &str)] = &[("CursorLock/CursorLock.asi", "lock"), ("CursorLock/CursorLock.ini", "key=F9"), ("CursorLock/ReadMe.md", "read")];
const CHESTS: &[(&str, &str)] = &[("ChestLines/Scripts/main.lua", "print(1)"), ("ChestLines/enabled.txt", ""), ("README.md", "read")];
const UE4SS: [&str; 6] = [guard::STARTER, "ue4ss/LICENSE.txt", "ue4ss/Mods/shared/UEHelpers/UEHelpers.lua", "ue4ss/UE4SS-settings.ini", "ue4ss/UE4SS.dll", "ue4ss/UE4SS_SDK_Backends/UE4SS.json"];

fn shaped(files: &str) -> (String, Shaped) {
    let d = tempfile::tempdir().unwrap();
    for f in files.split(" ; ") { let p = f.split('/').fold(d.path().to_path_buf(), |p, c| p.join(c)); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, f).unwrap(); }
    let s = shape(d.path(), "NTE Thing - For the mod's page").unwrap();
    let mut v: Vec<String> = walkdir::WalkDir::new(d.path()).into_iter().flatten().filter(|e| e.file_type().is_file()).map(|e| super::super::rel_name(d.path(), e.path())).collect();
    v.sort();
    (v.join(" ; "), s)
}

/// The mods with a program on GameBanana on 2026-12-25, by the file lists of their downloads.
#[test]
fn archives_come_into_shape() {
    for (archive, want) in [
        // 756749 and 720215: one mod in several versions, with the loader
        ("README.txt ; awaken/sp-greendamn.asi ; awaken/winmm.dll ; default/sp-greendamn.asi ; default/winmm.dll", "README.txt ; awaken/Win64/sp-greendamn.asi ; default/Win64/sp-greendamn.asi"),
        ("README.md ; driver/nte-greendamn.asi ; live2d/nte-greendamn.asi ; nte-greendamn.asi ; winmm.dll", "README.md ; Standard/Win64/nte-greendamn.asi ; driver/Win64/nte-greendamn.asi ; live2d/Win64/nte-greendamn.asi"),
        // 757479: UE4SS came along, and a program of its own for the settings
        ("Cam/AI_INSTALL_PROMPT.md ; Cam/Binaries/Win64/dwmapi.dll ; Cam/Binaries/Win64/ue4ss/LICENSE ; Cam/Binaries/Win64/ue4ss/Mods/CameraUnlock/Scripts/main.lua ; Cam/Binaries/Win64/ue4ss/Mods/CameraUnlock/camera.ini ; Cam/Binaries/Win64/ue4ss/Mods/CameraUnlock/spcamera.dll ; Cam/Binaries/Win64/ue4ss/Mods/mods.txt ; Cam/Binaries/Win64/ue4ss/UE4SS-settings.ini ; Cam/Binaries/Win64/ue4ss/UE4SS.dll ; Cam/Binaries/Win64/ue4ss/UE4SS_SDK_Backends/UE4SS.json ; Cam/CameraUnlockSettings.exe ; Cam/install.ps1",
            "Cam/AI_INSTALL_PROMPT.md ; Cam/CameraUnlockSettings.exe ; Cam/Win64/ue4ss/Mods/CameraUnlock/Scripts/main.lua ; Cam/Win64/ue4ss/Mods/CameraUnlock/camera.ini ; Cam/Win64/ue4ss/Mods/CameraUnlock/spcamera.dll ; Cam/install.ps1"),
        // 758062: its own scripts among UE4SS's
        ("SPBeauty/README.md ; SPBeauty/files/dwmapi.dll ; SPBeauty/files/ue4ss/Mods/BPModLoaderMod/Scripts/main.lua ; SPBeauty/files/ue4ss/Mods/BPModLoaderMod/load_order.txt ; SPBeauty/files/ue4ss/Mods/ConsoleCommandsMod/Scripts/set.lua ; SPBeauty/files/ue4ss/Mods/SPBeauty/Scripts/main.lua ; SPBeauty/files/ue4ss/Mods/SPBeauty/config.ini ; SPBeauty/files/ue4ss/Mods/shared/UEHelpers/UEHelpers.lua ; SPBeauty/files/ue4ss/UE4SS.dll ; SPBeauty/install.bat",
            "SPBeauty/README.md ; SPBeauty/files/Win64/ue4ss/Mods/SPBeauty/Scripts/main.lua ; SPBeauty/files/Win64/ue4ss/Mods/SPBeauty/config.ini ; SPBeauty/install.bat"),
        // 758446
        ("ChestLines/Scripts/main.lua ; ChestLines/enabled.txt ; README.md", "README.md ; Win64/ue4ss/Mods/ChestLines/Scripts/main.lua ; Win64/ue4ss/Mods/ChestLines/enabled.txt"),
        // 756981: the library's name is the mod
        ("README.txt ; SilverPalace/Binaries/Win64/SilverPalaceDualSense.ini ; SilverPalace/Binaries/Win64/dsound.dll", "README.txt ; Win64/SilverPalaceDualSense.ini ; Win64/dsound.dll"),
        // 756954, 760266, 675148
        ("README.txt ; SP_SideKeys.asi", "README.txt ; Win64/SP_SideKeys.asi"),
        ("CursorLock/CursorLock.asi ; CursorLock/CursorLock.ini ; CursorLock/ReadMe.md", "CursorLock/ReadMe.md ; CursorLock/Win64/CursorLock.asi ; CursorLock/Win64/CursorLock.ini"),
        ("Anticensor.asi ; Readme.txt ; cutils.dll ; version.dll", "Readme.txt ; Win64/Anticensor.asi ; Win64/cutils.dll"),
        // 740639: with .pak sets
        ("LICENSE.txt ; Optional-ASI-Loader/dsound.dll ; Res/Full/Core_1013_P.pak ; Res/Full/Core_1013_P.ucas ; Res/Full/Core_1013_P.utoc ; RideTogetherFullRuntime.asi ; licenses/MinHook.txt",
            "LICENSE.txt ; Res/Full/Core_1013_P.pak ; Res/Full/Core_1013_P.ucas ; Res/Full/Core_1013_P.utoc ; Win64/RideTogetherFullRuntime.asi ; licenses/MinHook.txt"),
        // a script alone, one in a folder without a Scripts, a program Aurora Launcher turned off, one for a subfolder
        ("speed.lua", "Win64/ue4ss/Mods/speed/Scripts/main.lua"),
        ("Fly/keys.json ; Fly/keys.lua ; Fly/main.lua", "Fly/Win64/ue4ss/Mods/NTEThing/Scripts/keys.json ; Fly/Win64/ue4ss/Mods/NTEThing/Scripts/keys.lua ; Fly/Win64/ue4ss/Mods/NTEThing/Scripts/main.lua"),
        ("Scripts/main.lua ; conf.json", "Win64/ue4ss/Mods/NTEThing/Scripts/main.lua ; Win64/ue4ss/Mods/NTEThing/conf.json"),
        // 762949, 749682, 757269, 730667: how the scripts for Neverness come
        ("Custom Weather Odds/Scripts/main.lua ; Custom Weather Odds/enabled.txt ; Custom Weather Odds/settings.txt", "Win64/ue4ss/Mods/Custom Weather Odds/Scripts/main.lua ; Win64/ue4ss/Mods/Custom Weather Odds/enabled.txt ; Win64/ue4ss/Mods/Custom Weather Odds/settings.txt"),
        ("README.txt ; main.lua", "README.txt ; Win64/ue4ss/Mods/NTEThing/Scripts/main.lua"),
        ("NTELoadingCustom_v1.0/README.txt ; NTELoadingCustom_v1.0/install_steps.png ; NTELoadingCustom_v1.0/main.lua", "NTELoadingCustom_v1.0/README.txt ; NTELoadingCustom_v1.0/Win64/ue4ss/Mods/NTEThing/Scripts/main.lua ; NTELoadingCustom_v1.0/install_steps.png"),
        ("NTECarColor/Scripts/main.lua ; NTECarColor/enabled.txt ; README.txt", "README.txt ; Win64/ue4ss/Mods/NTECarColor/Scripts/main.lua ; Win64/ue4ss/Mods/NTECarColor/enabled.txt"),
        // 751782: a program that uses the UE4SS it came with, and has no script of its own
        ("Kit/Mods/shared/UEHelpers/UEHelpers.lua ; Kit/README_Kit.txt ; Kit/UE4SS-settings.ini ; Kit/UE4SS.dll ; Kit/inspektor.asi ; Kit/ue4ss_LICENSE.txt", "Kit/.gachamod-ue4ss ; Kit/README_Kit.txt ; Kit/Win64/inspektor.asi ; Kit/ue4ss_LICENSE.txt"),
        ("Off.asi.disabled", "Win64/Off.asi"),
        ("HT/Binaries/Win64/plugins/Ride.asi", "Win64/plugins/Ride.asi"),
        // what is in shape stays as it is
        ("Win64/CursorLock.asi ; Win64/ue4ss/Mods/A/Scripts/main.lua", "Win64/CursorLock.asi ; Win64/ue4ss/Mods/A/Scripts/main.lua"),
    ] {
        let (got, s) = shaped(archive);
        assert_eq!(got, want, "{archive}");
        assert_eq!(s.left, None, "{archive}");
    }
    // its own programs stay in its folder, and only the ones to start are named
    assert_eq!(shaped("Cam/Binaries/Win64/ue4ss/Mods/A/Scripts/main.lua ; Cam/Set.exe ; Cam/Install.cmd").1.notes, ["The mod also has a program to start yourself: Set.exe. You find it in the mod's folder"]);
    assert_eq!(shaped("Documents/NTEEyeColor/a.bmp ; main.lua").1.notes, ["The mod reads the folder NTEEyeColor from your Documents. Copy it there from the mod's folder"]);
    assert_eq!(["Sprint Without Dodge", "NTEDecal - Images on Walls & Roads", "NTECompanion \u{2013} Your characters", "自由相机"].map(folder_name), ["SprintWithoutDodge", "NTEDecal", "NTECompanion", "Script"]);
    // nothing that can go in
    assert!(shaped("UniversalSigBypasser.asi").1.left.unwrap().starts_with("This is a mod loader"));
    assert!(shaped("helper.dll ; notes.txt").1.left.unwrap().starts_with("Nothing in the game loads helper.dll by itself"));
    assert_eq!(shaped("Skin/Skin_P.pak ; readme.txt").1, Shaped::default());
    // a folder that can be the only one there is keeps every file
    let d = tempfile::tempdir().unwrap();
    for f in ["CursorLock.asi", "winmm.dll", "Set.exe"] { fs::write(d.path().join(f), f).unwrap(); }
    keep_shape(d.path(), "x");
    assert!(d.path().join("winmm.dll").is_file() && d.path().join("Set.exe").is_file() && d.path().join("Win64").join("CursorLock.asi").is_file());
}

#[test]
fn it_goes_in_after_one_yes_and_only_while_it_is_on() {
    let w = World::new("sp");
    let id = w.install("Cursor Lock", LOCK);
    let m = crate::library::list(&w.db.lock().unwrap(), "sp").unwrap().remove(0);
    assert!(m.code && m.code_only, "the list says it brings a program");
    w.sync();
    assert!(w.there().is_empty(), "no loader before the yes");
    let s = w.state();
    assert_eq!((s.waiting[0].name.as_str(), s.needs, s.said_no), ("Cursor Lock", vec!["asi"], false));
    set(&w.db, "sp", false).unwrap();
    assert!(w.there().is_empty() && w.state().said_no, "a no is kept, so nothing asks again by itself");

    w.yes();
    assert_eq!(w.there(), ["CursorLock.asi", "CursorLock.ini", "winmm.dll"]);
    assert!(w.state().yes);
    assert_eq!(w.sync(), Default::default(), "the same again does nothing");
    // a start without mods, and the next one with them
    super::super::sync(&w.db, "sp", false).unwrap();
    assert!(w.there().is_empty());
    w.sync();
    assert_eq!(w.there().len(), 3);
    // the launcher cleaned up
    let k = super::super::code_keeper(&w.db, "sp", true).unwrap();
    for f in ["CursorLock.asi", "winmm.dll"] { fs::remove_file(w.win().join(f)).unwrap(); }
    k.look();
    assert_eq!(w.there().len(), 3);

    w.on(&id, false);
    w.sync();
    assert!(w.there().is_empty() && !w.win().join(guard::LIST).exists() && !w.data().join("programs").join("in-game.txt").exists(), "nothing is left");
    w.on(&id, true);
    w.sync();
    assert_eq!(w.there().len(), 3);
    // into the trash and back
    { let d = w.db.lock().unwrap(); crate::library::remove(&d, &w.data(), "sp", &[id], "removed").unwrap(); }
    w.sync();
    assert!(w.there().is_empty());
    {
        let d = w.db.lock().unwrap();
        let t = crate::library::trash_list(&d, "sp").unwrap()[0].id;
        crate::library::trash_restore(&d, t).unwrap();
        let all: Vec<String> = crate::library::list(&d, "sp").unwrap().into_iter().map(|m| m.id).collect();
        crate::library::set_enabled(&d, "sp", &all, true).unwrap();
    }
    w.sync();
    assert_eq!(w.there().len(), 3);
}

#[test]
fn both_loaders_come_and_go_with_what_needs_them() {
    let w = World::new("sp");
    let (lock, chests) = (w.install("Cursor Lock", LOCK), w.install("Chest Lines", CHESTS));
    w.yes();
    let mut all: Vec<String> = ["CursorLock.asi", "CursorLock.ini", "winmm.dll", "ue4ss/Mods/ChestLines/Scripts/main.lua", "ue4ss/Mods/ChestLines/enabled.txt"].iter().chain(&UE4SS).map(|s| s.to_string()).collect();
    all.sort();
    assert_eq!(w.there(), all, "UE4SS without its own mods");
    let set = fs::read_to_string(w.win().join("ue4ss/UE4SS-settings.ini")).unwrap();
    assert!(set.contains("HookProcessInternal = 0") && set.contains("HookBeginPlay = 0") && set.contains("HookEngineTick = 1") && set.contains("; Hook"), "{set}");
    // settings of UE4SS the player changed stay while it is there
    fs::write(w.win().join("ue4ss/UE4SS-settings.ini"), "mine").unwrap();
    w.sync();
    assert_eq!(fs::read_to_string(w.win().join("ue4ss/UE4SS-settings.ini")).unwrap(), "mine");
    // UE4SS and the script write beside themselves
    fs::write(w.win().join("ue4ss/UE4SS.log"), "log").unwrap();
    fs::create_dir_all(w.win().join("ue4ss/cache")).unwrap();
    fs::write(w.win().join("ue4ss/cache/a.cache"), "c").unwrap();
    fs::write(w.win().join("ue4ss/Mods/ChestLines/scan.txt"), "found").unwrap();
    w.on(&chests, false);
    w.sync();
    assert_eq!(w.there(), ["CursorLock.asi", "CursorLock.ini", "winmm.dll"]);
    assert!(!w.win().join("ue4ss").exists());
    assert_eq!(fs::read_to_string(w.dir(&chests).join("Win64/ue4ss/Mods/ChestLines/scan.txt")).unwrap(), "found", "what the script wrote is kept with it");
    w.on(&lock, false);
    w.on(&chests, true);
    w.sync();
    assert!(w.win().join("winmm.dll").is_file() && !w.win().join("dwmapi.dll").exists() && w.win().join("ue4ss/Mods/ChestLines/scan.txt").is_file(), "the ASI loader starts UE4SS");
}

#[test]
fn a_loader_that_is_there_is_enough() {
    let w = World::new("sp");
    fs::write(w.win().join("version.dll"), asi_mark()).unwrap();
    let ids = [w.install("Cursor Lock", LOCK), w.install("Chest Lines", CHESTS)];
    w.sync();
    // a loader from before it could start UE4SS is one for .asi files only, and none is asked about for those
    let s = w.state();
    assert_eq!((w.there(), s.clashes.iter().map(|c| (c.id.as_str(), c.why)).collect::<Vec<_>>()), (["CursorLock.asi", "CursorLock.ini", "version.dll"].map(String::from).to_vec(), vec![(ids[1].as_str(), Why::Foreign)]));
    fs::write(w.win().join("version.dll"), [asi_mark(), wide("\\*.cxx")].concat()).unwrap();
    w.sync();
    assert_eq!(w.there(), ["CursorLock.asi", "CursorLock.ini", "version.dll"]);
    assert_eq!(w.state().needs, ["ue4ss"]);
    // a UE4SS of the player's own, with what starts it: nothing to ask, whatever the ASI loader can do
    fs::write(w.win().join("version.dll"), asi_mark()).unwrap();
    fs::create_dir_all(w.win().join("ue4ss/Mods/Theirs")).unwrap();
    fs::write(w.win().join("dwmapi.dll"), wide("UE4SS.dll")).unwrap();
    for f in ["ue4ss/UE4SS.dll", "ue4ss/Mods/mods.txt"] { fs::write(w.win().join(f), "theirs").unwrap(); }
    w.sync();
    assert_eq!(w.there(), ["CursorLock.asi", "CursorLock.ini", "dwmapi.dll", "ue4ss/Mods/ChestLines/Scripts/main.lua", "ue4ss/Mods/ChestLines/enabled.txt", "ue4ss/Mods/mods.txt", "ue4ss/UE4SS.dll", "version.dll"]);
    assert!(w.state().waiting.is_empty());
    // another program has that name now (Anomaly): gachamod starts their UE4SS, after the yes
    fs::write(w.win().join("version.dll"), [asi_mark(), wide("\\*.cxx")].concat()).unwrap();
    fs::write(w.win().join("dwmapi.dll"), "anomaly").unwrap();
    w.sync();
    assert_eq!(w.state().needs, ["ue4ss"]);
    w.yes();
    assert!(w.win().join(guard::STARTER).is_file() && fs::read_to_string(w.win().join("ue4ss/UE4SS.dll")).unwrap() == "theirs");
    for id in &ids { w.on(id, false); }
    w.sync();
    assert_eq!(w.there(), ["dwmapi.dll", "ue4ss/Mods/mods.txt", "ue4ss/UE4SS.dll", "version.dll"]);
    assert!(w.win().join("ue4ss/Mods/Theirs").is_dir());
}

#[test]
fn a_loader_that_isnt_here_yet_keeps_the_mod_out() {
    let w = World::new("sp");
    fs::remove_file(w.at("data/nte-loader/loader.dll")).unwrap();
    // changed by somebody: as good as not there
    w.file("data/programs/UE4SS.zip", "not it");
    w.install("Cursor Lock", LOCK);
    w.install("Chest Lines", CHESTS);
    w.yes();
    assert!(w.there().is_empty());
    assert_eq!(w.state().missing, ["asi"]);
    w.file("data/nte-loader/loader.dll", [b"stand-in".as_slice(), &asi_mark()].concat());
    w.sync();
    assert_eq!((w.there(), w.state().missing), (["CursorLock.asi", "CursorLock.ini", "winmm.dll"].map(String::from).to_vec(), vec!["ue4ss"]));
    w.loaders();
    w.sync();
    assert!(w.win().join("CursorLock.asi").is_file() && w.win().join("ue4ss/UE4SS.dll").is_file() && w.state().missing.is_empty());
}

#[test]
fn somebody_elses_files_stay() {
    let w = World::new("sp");
    w.yes();
    for f in ["CursorLock.asi", "winmm.dll"] {
        fs::write(w.win().join(f), "theirs").unwrap();
        let id = w.install("Cursor Lock", LOCK);
        w.sync();
        assert_eq!(w.there(), [f]);
        let c = w.state().clashes;
        assert_eq!((c[0].file.as_str(), c[0].why), (f, Why::Foreign));
        w.on(&id, false);
        w.sync();
        assert_eq!(fs::read_to_string(w.win().join(f)).unwrap(), "theirs");
        fs::remove_file(w.win().join(f)).unwrap();
        crate::library::remove(&w.db.lock().unwrap(), &w.data(), "sp", &[id], "removed").unwrap();
    }
    // settings somebody left there are what the mod reads
    fs::write(w.win().join("CursorLock.ini"), "key=F1").unwrap();
    let id = w.install("Cursor Lock", LOCK);
    w.sync();
    assert_eq!(w.there(), ["CursorLock.asi", "CursorLock.ini", "winmm.dll"]);
    w.on(&id, false);
    w.sync();
    assert_eq!(fs::read_to_string(w.win().join("CursorLock.ini")).unwrap(), "key=F1");
    // the same program put there by hand becomes gachamod's to switch, and one that took its place is theirs
    fs::write(w.win().join("CursorLock.asi"), "lock").unwrap();
    w.on(&id, true);
    w.sync();
    fs::write(w.win().join("winmm.dll"), "a newer one of theirs").unwrap();
    w.on(&id, false);
    w.sync();
    assert_eq!(w.there(), ["CursorLock.ini", "winmm.dll"]);
    fs::remove_file(w.win().join("winmm.dll")).unwrap();
    // folders of the game's and its anti-cheat's
    for d in ["AntiCheatExpert", "Data"] { fs::create_dir_all(w.win().join(d)).unwrap(); }
    w.install("Nosy", &[("Binaries/Win64/Nosy.asi", "n"), ("Binaries/Win64/AntiCheatExpert/x.dll", "bad"), ("Binaries/Win64/Data/y.dll", "bad")]);
    w.sync();
    assert_eq!(w.there(), ["CursorLock.ini"]);
}

#[test]
fn the_players_settings_survive() {
    let w = World::new("sp");
    let id = w.install("Cursor Lock", LOCK);
    w.yes();
    let there = w.win().join("CursorLock.ini");
    fs::write(&there, "key=F2").unwrap();
    // the program makes a file of its own
    fs::write(w.win().join("CursorLock.json"), "{}").unwrap();
    fs::write(w.win().join("CursorLock.log"), "log").unwrap();
    w.on(&id, false);
    w.sync();
    assert!(w.there().is_empty(), "{:?}", w.there());
    w.on(&id, true);
    w.sync();
    assert_eq!((fs::read_to_string(&there).unwrap().as_str(), w.win().join("CursorLock.json").is_file()), ("key=F2", true));
    // changed in the library
    fs::write(w.dir(&id).join("Win64").join("CursorLock.ini"), "key=F3").unwrap();
    w.sync();
    assert_eq!(fs::read_to_string(&there).unwrap(), "key=F3");
    // an update keeps them, also a change that was only in the game, and so does the one after it
    fs::write(&there, "key=F4").unwrap();
    for body in ["lock 2", "lock 3"] {
        w.update(&id, "Cursor Lock", &[("CursorLock.asi", body), ("CursorLock.ini", "key=F9\nnew=1")]);
        assert_eq!((fs::read_to_string(&there).unwrap().as_str(), fs::read_to_string(w.win().join("CursorLock.asi")).unwrap().as_str(), w.win().join("CursorLock.json").is_file()), ("key=F4", body, true));
    }
    // settings nobody touched are the new version's
    let id = w.install("Plain", &[("Plain.asi", "1"), ("Plain.ini", "old")]);
    w.sync();
    w.update(&id, "Plain", &[("Plain.asi", "2"), ("Plain.ini", "new")]);
    assert_eq!(fs::read_to_string(w.win().join("Plain.ini")).unwrap(), "new");
}

/// What a script saved beside itself is there after off and on, an update whose folder has another name, and out of the trash.
#[test]
fn what_a_script_saved_survives() {
    let w = World::new("nte");
    let id = w.install("Stay Close", &[("Stay Close/Scripts/main.lua", "1"), ("Stay Close/enabled.txt", "")]);
    w.yes();
    let at = |name: &str| w.win().join("ue4ss").join("Mods").join(name);
    fs::write(at("Stay Close").join("distance.txt"), "3.5").unwrap();
    w.on(&id, false);
    w.sync();
    assert!(w.there().is_empty(), "{:?}", w.there());
    w.on(&id, true);
    w.sync();
    assert_eq!(fs::read_to_string(at("Stay Close").join("distance.txt")).unwrap(), "3.5");
    fs::write(at("Stay Close").join("distance.txt"), "4").unwrap();
    w.update(&id, "Stay Close", &[("Stay Close v2/Scripts/main.lua", "2"), ("Stay Close v2/enabled.txt", "")]);
    assert_eq!((fs::read_to_string(at("Stay Close v2").join("distance.txt")).unwrap().as_str(), at("Stay Close").exists()), ("4", false));
    fs::write(at("Stay Close v2").join("distance.txt"), "5").unwrap();
    { let d = w.db.lock().unwrap(); crate::library::remove(&d, &w.data(), "nte", &[id], "removed").unwrap(); }
    w.sync();
    assert!(w.there().is_empty(), "{:?}", w.there());
    { let d = w.db.lock().unwrap(); let t = crate::library::trash_list(&d, "nte").unwrap()[0].id; crate::library::trash_restore(&d, t).unwrap(); }
    let id = crate::library::list(&w.db.lock().unwrap(), "nte").unwrap()[0].id.clone();
    w.on(&id, true);
    w.sync();
    assert_eq!(fs::read_to_string(at("Stay Close v2").join("distance.txt")).unwrap(), "5");
}

/// The game has what it loaded until it is closed, and a script still writes its settings there.
#[test]
fn a_running_game_keeps_what_it_has() {
    let w = World::new("nte");
    let (a, b) = (w.install("One", &[("One/Scripts/main.lua", "1"), ("One/keep.txt", "x")]), w.install("Two", &[("Two/Scripts/main.lua", "2")]));
    w.on(&b, false);
    w.yes();
    let look = |running: bool| { let c = super::super::job(&w.db.lock().unwrap(), "nte", true).unwrap().unwrap().code.clone().while_running(running); plan(&c).apply(&c).unwrap() };
    w.on(&a, false);
    w.on(&b, true);
    let done = look(true);
    assert!(done.busy > 0 && w.win().join("ue4ss/Mods/One/Scripts/main.lua").is_file() && w.win().join("ue4ss/Mods/Two/Scripts/main.lua").is_file());
    fs::write(w.win().join("ue4ss/Mods/One/keep.txt"), "y").unwrap();
    assert_eq!(look(false).busy, 0);
    assert!(!w.win().join("ue4ss/Mods/One").exists());
    assert_eq!(fs::read_to_string(w.dir(&a).join("Win64/ue4ss/Mods/One/keep.txt")).unwrap(), "y");
}

#[test]
fn one_of_two_with_the_same_file_wins() {
    let w = World::new("sp");
    let a = w.install("Alpha", &[("Same.asi", "a"), ("A.dll", "x")]);
    let b = w.install("Beta", &[("Same.asi", "b")]);
    w.yes();
    let now = || fs::read_to_string(w.win().join("Same.asi")).unwrap();
    assert_eq!(now(), "a");
    let c = w.state().clashes;
    assert_eq!((c.len(), c[0].id.as_str(), c[0].other.as_deref(), c[0].why), (1, b.as_str(), Some("Alpha"), Why::Mod));
    assert!(crate::library::list(&w.db.lock().unwrap(), "sp").unwrap().iter().all(|m| m.conflicts == 1), "Mods counts it as a conflict");
    prefer(&w.db, "sp", &b).unwrap();
    w.sync();
    // all of the other one is out, not half
    assert_eq!((now().as_str(), w.win().join("A.dll").exists()), ("b", false));
    w.on(&b, false);
    w.sync();
    assert_eq!((now().as_str(), w.win().join("A.dll").exists()), ("a", true));
    // the loader's own name
    let c = w.install("Gamma", &[("winmm.dll", "mine")]);
    w.sync();
    assert_eq!(w.state().clashes.iter().map(|x| (x.id.clone(), x.why)).collect::<Vec<_>>(), [(c, Why::Loader)]);
    w.on(&a, false);
    w.sync();
    assert_eq!(fs::read_to_string(w.win().join("winmm.dll")).unwrap(), "mine", "free again without a mod that needs the loader");
}

/// Its .pak sets need no yes to the loader of its program, and go where they always went.
#[test]
fn a_mod_with_both() {
    let w = World::new("nte");
    let id = w.install("Ride Together", &[("Ride.asi", "ride"), ("Res/Ride_P.pak", "pak"), ("Res/Ride_P.utoc", "toc"), ("Res/Ride_P.ucas", "data"), ("Optional/dsound.dll", "loader")]);
    w.sync();
    let paks = w.at("Neverness To Everness/Client/WindowsNoEditor/HT/Content/Paks/~mods");
    assert!(w.there().is_empty() && paks.join("Ride_P.pak").is_file());
    w.yes();
    assert_eq!(w.there(), ["Ride.asi", "version.dll"]);
    w.on(&id, false);
    w.sync();
    assert!(w.there().is_empty() && !paks.exists());
}

/// Its versions are its parts: one is on, and the player picks in the mod's details.
#[test]
fn versions_of_one_mod() {
    let w = World::new("sp");
    let dir = w.unpacked("Green", &[("awaken/green.asi", "1"), ("default/green.asi", "2"), ("default/winmm.dll", "l")]);
    let o = crate::install::install_local(&w.db, &w.data(), "sp", &[dir.clone()], &[]).unwrap();
    let keys: Vec<String> = o.needs_choice.unwrap().into_iter().map(|c| c.key).collect();
    assert_eq!(keys, ["Green/awaken", "Green/default"]);
    let one = crate::install::install_local(&w.db, &w.data(), "sp", &[dir.clone()], &keys[1..]).unwrap().installed.remove(0);
    assert_eq!(parts(Path::new(&one.path)).iter().map(|p| (p.rel.clone(), fs::read_to_string(&p.path).unwrap())).collect::<Vec<_>>(), [("green.asi".to_string(), "2".to_string())]);
    let both = crate::install::install_local(&w.db, &w.data(), "sp", &[dir], &keys).unwrap().installed.remove(0);
    assert_eq!(both.parts, 2);
    assert_eq!(parts(Path::new(&both.path)).len(), 1, "one of the two is on");
}

/// Any program can write into the library. While gachamod runs as administrator, what it didn't bring itself waits for a word of the player's.
#[test]
fn a_planted_program_gets_no_rights_from_gachamod() {
    known::ADMIN.with(|a| a.set(true));
    let w = World::new("sp");
    let id = w.install("Cursor Lock", LOCK);
    w.yes();
    assert_eq!(w.there().len(), 3, "what it installs itself goes in");
    fs::write(w.dir(&id).join("Win64").join("CursorLock.asi"), "swapped").unwrap();
    w.file("lib/Dropped/Win64/dropped.asi", "x");
    crate::library::scan(&w.db, "sp").unwrap();
    w.sync();
    assert!(w.there().is_empty(), "{:?}", w.there());
    assert_eq!(w.state().strange.iter().map(|m| m.name.as_str()).collect::<BTreeSet<_>>(), ["Cursor Lock", "Dropped"].into());
    mine(&w.db, "sp", &id).unwrap();
    w.sync();
    assert_eq!(fs::read_to_string(w.win().join("CursorLock.asi")).unwrap(), "swapped");
    assert_eq!(w.state().strange.len(), 1);
    // without those rights there is nothing to hand on
    known::ADMIN.with(|a| a.set(false));
    w.sync();
    assert!(w.win().join("dropped.asi").is_file(), "{:?} {:?}", w.there(), w.state());
}

/// Dropped into Mods as the author packed them.
#[test]
fn a_folder_dropped_into_mods() {
    let w = World::new("nte");
    for (f, b) in [("lib/Sprint Fix/Scripts/main.lua", "s"), ("lib/Sprint Fix/enabled.txt", ""), ("lib/Other/Free Cam/FreeCam.asi", "c"), ("lib/Other/Free Cam/FreeCam.ini", "i"), ("lib/Notes/readme.txt", "r")] { w.file(f, b); }
    let mut all: Vec<(String, bool)> = crate::library::scan(&w.db, "nte").unwrap().into_iter().map(|m| (m.name, m.code)).collect();
    all.sort();
    assert_eq!(all, [("Free Cam".to_string(), true), ("Sprint Fix".to_string(), true)]);
    w.yes();
    assert!(w.win().join("ue4ss/Mods/Sprint Fix/Scripts/main.lua").is_file() && w.win().join("FreeCam.asi").is_file() && w.win().join("FreeCam.ini").is_file());
}

/// Anomaly has the name UE4SS's own stand-in has, and does the work of a mod that lets the game take others.
#[test]
fn beside_anomaly() {
    let w = World::new("nte");
    w.db.lock().unwrap().set_setting(super::super::anomaly::SETTING, "1").unwrap();
    fs::write(w.win().join("dwmapi.dll"), "anomaly").unwrap();
    w.install("Chest Lines", CHESTS);
    let green = w.install("Green", &[("nte-greendamn.asi", "g"), ("winmm.dll", "l")]);
    w.yes();
    let mut all: Vec<String> = ["dwmapi.dll", "version.dll", "ue4ss/Mods/ChestLines/Scripts/main.lua", "ue4ss/Mods/ChestLines/enabled.txt"].iter().chain(&UE4SS).map(|s| s.to_string()).collect();
    all.sort();
    assert_eq!(w.there(), all);
    assert_eq!(w.state().clashes.iter().map(|c| (c.id.clone(), c.why)).collect::<Vec<_>>(), [(green.clone(), Why::Anomaly)]);
    // without Anomaly that mod does what gachamod's loader for .pak mods does, also when that one is wanted
    { let d = w.db.lock().unwrap(); d.set_setting(super::super::anomaly::SETTING, "0").unwrap(); d.set_setting(super::super::sigcheck::SETTING, "1").unwrap(); }
    w.sync();
    assert!(w.win().join("nte-greendamn.asi").is_file() && w.win().join("version.dll").is_file() && !w.win().join("UniversalSigBypasser.asi").exists());
    w.on(&green, false);
    w.sync();
    assert!(!w.win().join("nte-greendamn.asi").exists() && w.win().join("version.dll").is_file());
}

/// What UE4SS says about a start.
#[test]
fn a_start_with_scripts() {
    let w = World::new("nte");
    assert!(!has_scripts(&w.win()));
    w.install("Chest Lines", CHESTS);
    w.yes();
    assert!(has_scripts(&w.win()));
    let before = std::time::SystemTime::now() - std::time::Duration::from_secs(5);
    assert_eq!(log_says(&w.win(), before), None);
    for (t, says) in [("Setting up mods...\nStarting mods (from enabled.txt", None), ("Mod 'ChestLines' has enabled.txt, starting mod.", Some(true)), ("[Error] Fatal Error: PS scan timed out", Some(false))] {
        fs::write(w.win().join("ue4ss/UE4SS.log"), t).unwrap();
        assert_eq!(log_says(&w.win(), before), says, "{t}");
    }
    assert_eq!(log_says(&w.win(), std::time::SystemTime::now() + std::time::Duration::from_secs(5)), None, "of an older start");
    use super::super::CameUp::*;
    assert!(line(Yes, Some(true)).is_none() && line(NoGame, None).is_none() && line(Without, Some(false)).unwrap().contains("this version") && line(Closed, None).is_none());
}

#[test]
fn a_hostile_list_harms_nobody() {
    let w = World::new("sp");
    let win = w.win();
    fs::write(win.join("ours.asi"), "o").unwrap();
    fs::write(win.join("AntiCheat.sys"), "x").unwrap();
    fs::create_dir_all(win.join("AntiCheatExpert")).unwrap();
    fs::write(win.join("AntiCheatExpert").join("ace.dll"), "x").unwrap();
    let outside = w.file("Silver Palace/letter.ini", "x");
    let exe = "SilverPalaceClient-Win64-Shipping.exe";
    let mut l = List::default();
    for rel in ["AntiCheat.sys", "AntiCheatExpert/ace.dll", "../../../letter.ini", exe, "C:/letter.ini", "a:b.ini", "x/../ours.ini", "con.ini", "OptiScaler.ini", "gachamod-programs.json", "plugins/gachamod-ue4ss.cxx", "x.cxx", "", "/", ".ini", "a//b.ini"] {
        assert!(!guard::good(rel), "{rel}");
        l.files.insert(rel.into(), Item { sha256: guard::sha(b"x"), ..Default::default() });
    }
    // a program is known by what it holds
    l.files.insert("ours.asi".into(), Item { sha256: guard::sha(b"another"), code: true, ..Default::default() });
    l.dirs = vec!["AntiCheatExpert".into(), "..".into(), "../..".into()];
    guard::save(&win, &l).unwrap();
    assert_eq!(guard::clear(&win), 0);
    assert!(outside.is_file() && win.join("AntiCheat.sys").is_file() && win.join("AntiCheatExpert").join("ace.dll").is_file() && win.join("ours.asi").is_file() && win.join(exe).is_file());
    for (rel, b) in [("../x.asi", "x"), ("x.exe", "x"), ("ours.asi", "mine"), ("AntiCheatExpert/x.dll", "x")] { assert!(guard::put(&win, &mut List::default(), rel, b.as_bytes()).is_err(), "{rel}"); }
    assert_eq!(fs::read_to_string(win.join("ours.asi")).unwrap(), "o");

    // folders that only look like a game's, and links that lead somewhere else
    let plain = w.at("letters");
    fs::create_dir_all(&plain).unwrap();
    fs::write(plain.join("a.ini"), "x").unwrap();
    guard::save(&plain, &List { files: [("a.ini".to_string(), Item { sha256: guard::sha(b"x"), ..Default::default() })].into(), ..Default::default() }).unwrap();
    w.file("data/programs/in-game.txt", format!("{}\nrelative\\Binaries\\Win64\n\n", plain.display()));
    assert_eq!(guard::places(&w.data()).iter().map(|p| guard::clear(p)).sum::<u32>(), 0);
    assert!(plain.join("a.ini").is_file());
    #[cfg(windows)]
    {
        let fake = w.at("fake/Binaries");
        fs::create_dir_all(&fake).unwrap();
        let link = |at: &Path, to: &Path| assert!(std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(at).arg(to).output().unwrap().status.success());
        link(&fake.join("Win64"), &plain);
        assert_eq!(guard::clear(&fake.join("Win64")), 0);
        assert!(plain.join("a.ini").is_file());
        // a link below the game's folder
        link(&win.join("plugins"), &plain);
        let l = List { files: [("plugins/a.ini".to_string(), Item { sha256: guard::sha(b"x"), ..Default::default() })].into(), ..Default::default() };
        assert_eq!(guard::take(&win, &l, "plugins/a.ini"), Took::Theirs);
        assert!(guard::put(&win, &mut List::default(), "plugins/b.ini", b"x").is_err() && plain.join("a.ini").is_file());
        fs::remove_dir(win.join("plugins")).unwrap();
        fs::remove_dir(fake.join("Win64")).unwrap();
    }
}

/// gachamod is closed at any moment, going in and going out: the next look puts everything right, and off leaves the game's folder as it was.
#[test]
fn stopped_at_every_step() {
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|i| if !i.to_string().contains("stopped here") { eprintln!("{i}") }));
    let r = std::panic::catch_unwind(|| {
        let w = World::new("sp");
        fs::write(w.win().join("theirs.asi"), "theirs").unwrap();
        let ids = [w.install("Cursor Lock", LOCK), w.install("Chest Lines", CHESTS)];
        w.yes();
        let full = w.there();
        let mut steps = 0;
        for on in [false, true] {
            for n in 0.. {
                for id in &ids { w.on(id, !on); }
                w.sync();
                for id in &ids { w.on(id, on); }
                guard::STOP_AT.with(|s| s.set(Some(n)));
                let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| w.sync())).is_ok();
                guard::STOP_AT.with(|s| s.set(None));
                w.sync();
                assert_eq!(w.there(), if on { full.clone() } else { vec!["theirs.asi".to_string()] }, "stopped at {n}, on: {on}");
                assert_eq!(fs::read_to_string(w.win().join("theirs.asi")).unwrap(), "theirs");
                if done { break; }
                steps += 1;
            }
        }
        steps
    });
    std::panic::set_hook(hook);
    assert!(r.unwrap() > 20);
}

#[test]
fn another_part_of_gachamod_takes_over_the_loader() {
    let w = World::new("sp");
    w.install("Cursor Lock", LOCK);
    w.yes();
    // the one for .pak mods is the same file: it only comes off the list. Silverium's is another: gachamod's goes
    loader_out(&w.win(), "winmm.dll", false);
    assert!(w.win().join("winmm.dll").is_file() && !guard::read(&w.win()).files.contains_key("winmm.dll"));
    fs::remove_file(w.win().join("winmm.dll")).unwrap();
    w.sync();
    loader_out(&w.win(), "winmm.dll", true);
    assert!(!w.win().join("winmm.dll").exists());
    w.sync();
    assert!(w.win().join("winmm.dll").exists());
    // with Silverium on, its own is the one
    w.db.lock().unwrap().set_setting("sp.silverium", "1").unwrap();
    w.sync();
    assert_eq!(w.there(), ["CursorLock.asi", "CursorLock.ini"]);
}

#[test]
fn a_moved_game_and_a_reset() {
    let w = World::new("sp");
    w.install("Cursor Lock", LOCK);
    w.yes();
    fs::write(w.win().join("CursorLock.ini"), "key=F7").unwrap();
    // the game is somewhere else now
    let (from, to) = (w.at("Silver Palace"), w.at("Moved").join("Silver Palace"));
    for e in walkdir::WalkDir::new(&from).into_iter().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "exe")) { let t = to.join(e.path().strip_prefix(&from).unwrap()); fs::create_dir_all(t.parent().unwrap()).unwrap(); fs::copy(e.path(), t).unwrap(); }
    fs::create_dir_all(to.join("SilverPalace").join("Content").join("Paks")).unwrap();
    { let d = w.db.lock().unwrap(); let p = crate::games::paths(&d, "sp").unwrap(); crate::games::save_paths(&d, "sp", &crate::games::GamePaths { game_dir: Some(to.to_string_lossy().into()), ..p }).unwrap(); }
    w.sync();
    let new = to.join("SilverPalace").join("Binaries").join("Win64");
    assert!(w.there().is_empty() && !w.win().join(guard::LIST).exists());
    assert_eq!(fs::read_to_string(new.join("CursorLock.ini")).unwrap(), "key=F7");
    assert_eq!(super::super::leave_games(&w.db).unwrap(), 0);
    assert!(!new.join("CursorLock.asi").exists() && !new.join("winmm.dll").exists() && !new.join(guard::LIST).exists());
}

/// Shared with somebody else, with all it needs to run there and without gachamod's own notes.
#[test]
fn in_a_pack() {
    let a = World::new("sp");
    let ids = vec![a.install("Cursor Lock", LOCK), a.install("Chest Lines", CHESTS), a.install("Kit", &[("kit.asi", "k"), ("UE4SS.dll", "theirs")])];
    a.yes();
    let dest = a.at("out/Mine.gmod");
    fs::create_dir_all(dest.parent().unwrap()).unwrap();
    let req = crate::pack::ExportRequest { game: "sp".into(), mod_ids: ids, files: "files".into(), dest: dest.to_string_lossy().into(), ..Default::default() };
    crate::pack::export(&a.db, &req, &|_, _| {}).unwrap();
    assert!(!fs::read(&dest).unwrap().windows(SHIPPED.len()).any(|w| w == SHIPPED.as_bytes()), "gachamod's own note stays at home");

    let b = World::new("sp");
    let opts = crate::pack::ImportOptions { on_existing: "skip".into(), into: crate::pack::Destination { kind: "none".into(), ..Default::default() }, ..Default::default() };
    let r = crate::pack::import(&b.db, &dest, &opts, &|_, _| {}).unwrap();
    assert_eq!(r.added.len(), 3, "{:?}", r.notes);
    b.yes();
    for m in crate::library::list(&b.db.lock().unwrap(), "sp").unwrap() { assert!(m.code && m.code_only, "{}", m.name); }
    let kit = crate::library::list(&b.db.lock().unwrap(), "sp").unwrap().into_iter().find(|m| m.name == "Kit").unwrap().id;
    b.on(&kit, true);
    b.sync();
    assert!(b.win().join("kit.asi").is_file() && b.win().join("ue4ss/UE4SS.dll").is_file(), "it says that it uses UE4SS");
    for id in &r.added { b.on(id, true); }
    b.sync();
    assert!(b.win().join("CursorLock.asi").is_file() && b.win().join("ue4ss/Mods/ChestLines/Scripts/main.lua").is_file());
}

/// The real releases (10 MB, from their authors' pages): packed as `ue4ss_parts` expects, and with what the pieces here rely on.
#[tokio::test]
#[ignore]
async fn the_real_loaders_go_in() {
    let d = tempfile::tempdir().unwrap();
    get(&crate::http_client().unwrap(), d.path(), &["asi", "ue4ss"], |_, _| {}).await.unwrap();
    let w = World::new("sp");
    for f in ["nte-loader/loader.dll", "programs/UE4SS.zip"] { fs::copy(d.path().join(f), w.data().join(f)).unwrap(); }
    w.install("Cursor Lock", LOCK);
    w.install("Chest Lines", CHESTS);
    w.yes();
    for f in UE4SS.iter().chain(&["winmm.dll"]) { assert!(w.win().join(f).is_file(), "{f}"); }
    let set = fs::read_to_string(w.win().join("ue4ss/UE4SS-settings.ini")).unwrap();
    assert!(set.contains("HookProcessInternal = 0"), "{set}");
}

/// Real archives from GameBanana, one after the other through the real install, with the real loaders when `GM_LOADERS` names gachamod's data folder of
/// a PC that has them. `GM_MODS`: a folder with `sp` and `nte` in it, and the archives in those. Prints what lies in the game after each.
#[test]
#[ignore]
fn real_archives_go_in() {
    let Some(from) = std::env::var_os("GM_MODS").map(PathBuf::from) else { return };
    for game in ["nte", "sp"] {
        let w = World::new(game);
        if let Some(l) = std::env::var_os("GM_LOADERS").map(PathBuf::from) { for f in ["nte-loader/loader.dll", "programs/UE4SS.zip"] { fs::copy(l.join(f), w.data().join(f)).unwrap(); } }
        let mut all: Vec<PathBuf> = fs::read_dir(from.join(game)).into_iter().flatten().flatten().map(|e| e.path()).collect();
        all.sort();
        let (mut asked, mut was) = (0, Vec::new());
        for a in all {
            let name = a.file_stem().unwrap().to_string_lossy().into_owned();
            let o = match crate::install::install_local(&w.db, &w.data(), game, &[a], &[]) { Ok(o) => o, Err(e) => { println!("{game} {name}: {e}"); continue } };
            let o = match o.needs_choice { Some(c) => { println!("  versions: {:?}", c.iter().map(|c| &c.key).collect::<Vec<_>>()); continue } None => o };
            for m in &o.installed { w.on(&m.id, true); }
            w.sync();
            if !w.state().waiting.is_empty() { asked += 1; w.yes(); }
            let (now, s) = (w.there(), w.state());
            println!("{game} {name}: {:?} {:?}\n    in the game: {:?}{}", o.installed.iter().map(|m| (&m.name, m.code, m.code_only)).collect::<Vec<_>>(), o.notes, now.iter().filter(|f| !was.contains(*f)).collect::<Vec<_>>(), if s.clashes.is_empty() { String::new() } else { format!("\n    {:?}", s.clashes) });
            assert!(s.waiting.is_empty() && s.missing.is_empty());
            was = now;
        }
        println!("{game}: asked {asked} times");
        assert!(asked <= 1);
        let ids: Vec<String> = crate::library::list(&w.db.lock().unwrap(), game).unwrap().into_iter().map(|m| m.id).collect();
        for id in &ids { w.on(id, false); }
        w.sync();
        assert!(w.there().is_empty(), "{:?}", w.there());
    }
}

// ── a mod's settings ──

/// The ini of GameBanana 756981 in short, with its comments and a setting no window knows.
const PAD_INI: &str = "; Controller configuration\r\n[DualSense]\r\n; Stick deadzones (0.00 - 0.40)\r\nLeftDeadzone=0.14\r\nRightDeadzone = 0.14 ; right\r\n\r\nLightbarR=110\r\nLightbarG=175\r\n;TriggerMode=3\r\nTriggerMode=1\r\nChainLoadDLL=\r\n";
const SAFE_LINE: &str = "\r\n; writes the game's own switch\r\nForcePS5Icons=1\r\n";
const PAD_AT: &str = "SilverPalaceDualSense.ini";
fn pad(ini: &str) -> Vec<(&str, &str)> { vec![("README.txt", "read"), ("SilverPalace/Binaries/Win64/dsound.dll", "hid"), ("SilverPalace/Binaries/Win64/SilverPalaceDualSense.ini", ini)] }
fn value(key: &str, value: &str) -> settings::Value { settings::Value { section: "DualSense".into(), key: key.into(), value: value.into() } }
const ENGINE: &str = "Silver Palace/SilverPalace/Saved/Config/WindowsClient/Engine.ini";
const OWN_ENGINE: &str = "[Core.System]\r\nPaths=../../../Engine/Content\r\n\r\n[ConsoleVariables]\r\nr.Mine=1\r\n\r\n[SystemSettings]\r\nApplicationScale=1.2\r\n";
impl World {
    fn in_game(&self, f: &str) -> String { fs::read_to_string(self.win().join(f)).unwrap() }
    fn engine(&self) -> String { crate::placed::sync(&self.db, self.game, true).unwrap(); fs::read_to_string(self.at(ENGINE)).unwrap_or_default() }
}

#[test]
fn a_setting_changes_and_the_rest_stays() {
    let w = World::new("sp");
    let id = w.install("Controller", &pad(PAD_INI));
    w.sync();
    assert_eq!(w.there(), [PAD_AT, "dsound.dll"], "its program needs no loader");
    let now = settings::read(&w.db, "sp", &id).unwrap();
    assert_eq!((now.len(), now[0].file.as_str()), (1, PAD_AT));
    assert_eq!(now[0].values.iter().map(|v| format!("{}={}", v.key, v.value)).collect::<Vec<_>>(), ["LeftDeadzone=0.14", "RightDeadzone=0.14", "LightbarR=110", "LightbarG=175", "TriggerMode=1", "ChainLoadDLL="]);

    settings::set(&w.db, "sp", &id, PAD_AT, &[value("RightDeadzone", "0.2"), value("TriggerMode", "2"), value("LightbarR", "0")]).unwrap();
    w.sync();
    let want = PAD_INI.replace("= 0.14 ; right", "= 0.2 ; right").replace("\r\nTriggerMode=1", "\r\nTriggerMode=2").replace("R=110", "R=0");
    assert_eq!(w.in_game(PAD_AT), want, "in the game, with every comment");
    assert_eq!(fs::read_to_string(w.dir(&id).join("Win64").join(PAD_AT)).unwrap(), want, "and in the mod's folder");

    // the player's own change in the game's folder counts, and the next one goes on top of it
    fs::write(w.win().join(PAD_AT), want.replace("LeftDeadzone=0.14", "LeftDeadzone=0.3")).unwrap();
    assert_eq!(settings::read(&w.db, "sp", &id).unwrap()[0].values[0].value, "0.3");
    settings::set(&w.db, "sp", &id, PAD_AT, &[value("LightbarG", "255")]).unwrap();
    w.sync();
    assert!(w.in_game(PAD_AT).contains("LeftDeadzone=0.3") && w.in_game(PAD_AT).contains("LightbarG=255"));

    // all or nothing, and never a way to another program
    let was = w.in_game(PAD_AT);
    assert!(settings::set(&w.db, "sp", &id, PAD_AT, &[value("TriggerMode", "0"), value("Gone", "1")]).is_err());
    for bad in ["evil.dll", "C:\\x\\evil.dll", "../x", "1\r\nChainLoadDLL=x"] { assert!(settings::set(&w.db, "sp", &id, PAD_AT, &[value("ChainLoadDLL", bad)]).is_err(), "{bad}"); }
    assert!(settings::set(&w.db, "sp", &id, "dsound.dll", &[value("TriggerMode", "0")]).is_err());
    w.sync();
    assert_eq!(w.in_game(PAD_AT), was);

    // off: its log goes too, which is called like its settings
    fs::write(w.win().join("SilverPalaceDualSense.log"), "started").unwrap();
    w.on(&id, false);
    w.sync();
    assert!(w.there().is_empty(), "{:?}", w.there());
    assert_eq!(settings::read(&w.db, "sp", &id).unwrap()[0].values[3].value, "255", "and the settings stay with the mod");
}

#[test]
fn settings_go_along_to_a_version_with_more_of_them() {
    let w = World::new("sp");
    let id = w.install("Controller", &pad(PAD_INI));
    settings::set(&w.db, "sp", &id, PAD_AT, &[value("TriggerMode", "3")]).unwrap();
    let newer = PAD_INI.replace("; Stick deadzones", "; Both sticks") + SAFE_LINE;
    w.update(&id, "Controller", &pad(&newer));
    assert_eq!(w.in_game(PAD_AT), newer.replace("\r\nTriggerMode=1", "\r\nTriggerMode=3"));
    // one that took a setting out gets the player's file as it is
    w.update(&id, "Controller", &pad("[DualSense]\r\nTriggerMode=1\r\n"));
    assert!(w.in_game(PAD_AT).contains("ForcePS5Icons=1") && w.in_game(PAD_AT).contains("TriggerMode=3"));
}

/// The edition with icons that stay needs a line in the game's own settings, which it writes itself and would leave there.
#[test]
fn a_line_for_the_game_goes_in_and_out_with_the_mod() {
    let w = World::new("sp");
    w.file(ENGINE, OWN_ENGINE);
    let id = w.install("Controller", &pad(&(PAD_INI.to_string() + SAFE_LINE)));
    let with = OWN_ENGINE.replace("r.Mine=1\r\n", "r.Mine=1\r\nSP.KeyIcon.ForceDeviceSet=2\r\n");
    assert_eq!(w.engine(), with);
    settings::set(&w.db, "sp", &id, PAD_AT, &[value("ForcePS5Icons", "0")]).unwrap();
    assert_eq!(w.engine(), OWN_ENGINE, "the switch in the mod's settings is off");
    settings::set(&w.db, "sp", &id, PAD_AT, &[value("ForcePS5Icons", "1")]).unwrap();
    assert_eq!(w.engine(), with);
    w.on(&id, false);
    assert_eq!(w.engine(), OWN_ENGINE);
    // the edition without that setting asks for nothing
    let main = w.install("Main", &pad(PAD_INI));
    assert_eq!((w.engine(), w.on(&main, false)), (OWN_ENGINE.to_string(), ()));
}

/// The edition that is only that line. Newer ones of it are a script, which never runs.
#[test]
fn icons_only_is_a_line_in_the_games_settings() {
    let bat = "@echo off\r\nset \"SP_INI=Engine.ini\"\r\npowershell -Command \"$out.Add('[ConsoleVariables]'); $out.Add('SP.KeyIcon.ForceDeviceSet=2')\"\r\n";
    let packed: [&[(&str, &str)]; 2] = [
        &[("Install_PS5_Icons.bat", bat), ("Uninstall_PS5_Icons.bat", "sp\\.keyicon\\.forcedeviceset"), ("README.txt", "Add [ConsoleVariables] SP.KeyIcon.ForceDeviceSet=2")],
        &[("SilverPalace/Saved/Config/WindowsClient/Engine.ini", "[ConsoleVariables]\nSP.KeyIcon.ForceDeviceSet=2\n"), ("README.txt", "read")],
    ];
    for files in packed {
        let w = World::new("sp");
        w.file(ENGINE, OWN_ENGINE);
        let id = w.install("Icons", files);
        let m = crate::library::get(&w.db.lock().unwrap(), "sp", &id).unwrap();
        assert_eq!((m.goes, m.code, m.enabled), (Some(crate::model::Goes::Settings), false, true));
        w.sync();
        assert!(w.there().is_empty(), "nothing goes beside the game's exe: {:?}", w.there());
        let with = OWN_ENGINE.replace("r.Mine=1\r\n", "r.Mine=1\r\nSP.KeyIcon.ForceDeviceSet=2\r\n");
        assert_eq!(w.engine(), with);
        // the game drops it when it closes, and the player changed something there
        fs::write(w.at(ENGINE), OWN_ENGINE.replace("ApplicationScale=1.2", "ApplicationScale=1.4")).unwrap();
        assert_eq!(w.engine(), with.replace("ApplicationScale=1.2", "ApplicationScale=1.4"), "back in, and the rest is theirs");
        assert!(crate::library::list(&w.db.lock().unwrap(), "sp").unwrap().iter().any(|m| m.id == id), "a scan keeps it");
        crate::library::scan(&w.db, "sp").unwrap();
        assert!(crate::library::get(&w.db.lock().unwrap(), "sp", &id).unwrap().enabled);
        w.on(&id, false);
        assert_eq!(w.engine(), OWN_ENGINE.replace("ApplicationScale=1.2", "ApplicationScale=1.4"));
        // a game that has no such file yet gets one, and loses it again
        fs::remove_file(w.at(ENGINE)).unwrap();
        w.on(&id, true);
        assert_eq!(w.engine(), "[ConsoleVariables]\r\nSP.KeyIcon.ForceDeviceSet=2\r\n");
        assert_eq!(crate::placed::leave_games(&w.db).unwrap(), 0);
        assert!(!w.at(ENGINE).exists());
    }
    // a script that does something else stays what it is
    let w = World::new("sp");
    let dir = w.unpacked("Other", &[("Install.bat", "copy a b")]);
    assert!(crate::install::install_local(&w.db, &w.data(), "sp", &[dir], &[]).unwrap().installed.is_empty());
}

#[test]
fn one_beside_the_exe_is_found_with_its_settings() {
    let w = World::new("sp");
    let project = w.at("Silver Palace/SilverPalace");
    // a library of Windows that nobody knows isn't offered
    fs::write(w.win().join("dsound.dll"), "hid").unwrap();
    assert!(by_hand(&project).is_empty());
    fs::write(w.win().join(PAD_AT), PAD_INI).unwrap();
    let found = by_hand(&project);
    assert_eq!(found.iter().map(|l| (l.rel.as_str(), l.on)).collect::<Vec<_>>(), [("Native PS5 and PS4 Controller", true)]);
    assert!(is_program(&found[0].at));
    let to = w.at("lib/Native PS5 and PS4 Controller");
    copy_program(&found[0].at, &to).unwrap();
    assert_eq!(fs::read_to_string(to.join("Win64").join(PAD_AT)).unwrap(), PAD_INI);
    assert!(to.join("Win64/dsound.dll").is_file());
    assert_eq!(lay_of(&found[0].at).iter().map(|f| Path::new(f).file_name().unwrap().to_string_lossy().into_owned()).collect::<Vec<_>>(), ["dsound.dll", PAD_AT]);
}

/// The three real editions (GM_PAD: a folder with the unpacked archives), read as files, never run: what each puts where.
#[test]
#[ignore]
fn the_real_controller_mod() {
    let Some(from) = std::env::var_os("GM_PAD").map(PathBuf::from) else { return };
    for a in fs::read_dir(from).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "zip")) {
        let w = World::new("sp");
        w.file(ENGINE, OWN_ENGINE);
        let o = crate::install::install_local(&w.db, &w.data(), "sp", &[a.clone()], &[]).unwrap();
        let m = &o.installed[0];
        w.on(&m.id, true);
        w.sync();
        println!("{:?}: goes {:?}, code {}, notes {:?}\n  beside the exe {:?}\n  engine line {}", a.file_name().unwrap(), m.goes, m.code, o.notes, w.there(), w.engine().contains("SP.KeyIcon.ForceDeviceSet=2"));
        for i in settings::read(&w.db, "sp", &m.id).unwrap() { println!("  {}: {}", i.file, i.values.iter().map(|v| format!("{}={}", v.key, v.value)).collect::<Vec<_>>().join(" ")); }
        w.on(&m.id, false);
        w.sync();
        assert!(w.there().is_empty() && w.engine() == OWN_ENGINE);
    }
}
