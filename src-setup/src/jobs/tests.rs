use super::*;
use base64::Engine;
use std::fs;

/// The key and signature minisign's own library is tested with: a signature of the four bytes "test".
const KEY: &str = "untrusted comment: minisign public key\nRWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3";
const SIG: &str = "untrusted comment: signature from minisign secret key\nRUQf6LRCGA9i559r3g7V1qNyJDApGip8MfqcadIgT9CuhV3EMhHoN1mGTkUidF/z7SrlQgXdy8ofjb7bNJJylDOocrCo8KLzZwo=\ntrusted comment: timestamp:1556193335\tfile:test\ny/rUw2y8/hOUYjZU71eHp/Wo1KZ40fGy2VJEDl34XMJM+TX48Ss/17u3IvIfbVR1FkZZSNCisQbuQY+bHwhEBg==";

fn b64(s: &str) -> String { base64::engine::general_purpose::STANDARD.encode(s) }

/// This test program as the harmless installer: started from one of setup's folders it writes down its %TEMP% beside
/// itself. On its own it does nothing.
#[test]
fn stand_in() {
    let exe = std::env::current_exe().unwrap();
    if exe.to_string_lossy().contains("gachamod-setup-") && exe.ends_with("gachamod_1.2.3_setup.exe") { fs::write(exe.with_extension("ran"), std::env::temp_dir().to_string_lossy().as_bytes()).unwrap(); }
}

#[test]
fn an_update_is_held_before_its_checked_and_a_swapped_one_is_refused() {
    let d = tempfile::tempdir().unwrap();
    let (exe, sig) = (d.path().join("gachamod_1.2.3_x64-setup.exe"), d.path().join("update.sig"));
    fs::write(&exe, b"test").unwrap();
    fs::write(&sig, b64(SIG)).unwrap();
    let key = b64(KEY);
    let good = Installer::signed(&exe, Some(&sig), &key).unwrap();
    // from the check until NSIS is done with it nobody can put another file there
    let other = d.path().join("evil.exe");
    fs::write(&other, b"evil").unwrap();
    assert!(fs::write(good.file.path(), b"evil").is_err() && fs::remove_file(good.file.path()).is_err() && fs::rename(&other, good.file.path()).is_err());
    assert_eq!(good.file.read().unwrap(), b"test");
    drop(good);
    let refused = |why: &str| assert!(Installer::signed(&exe, Some(&sig), &key).err().unwrap().contains("isn't signed"), "{why}");
    // swapped while it waited on the disk
    fs::rename(&other, &exe).unwrap();
    refused("another file");
    fs::write(&exe, b"test ").unwrap();
    refused("one byte more");
    fs::write(&exe, b"test").unwrap();
    assert!(Installer::signed(&exe, None, &key).is_err(), "no signature");
    assert!(Installer::update(&exe, Some(&sig)).is_err(), "signed with somebody else's key");
}

#[test]
fn setup_starts_its_own_copy_and_takes_it_away() {
    let _one = sys::tests::starts();
    let me = fs::read(std::env::current_exe().unwrap()).unwrap();
    for own_temp in [false, true] {
        let i = Installer::save("gachamod_1.2.3_setup.exe", &me, UNPACK).unwrap();
        let (exe, folder) = (i.file.path().to_path_buf(), i.folder.as_ref().unwrap().path().to_path_buf());
        assert!(i.start_quietly("--exact jobs::tests::stand_in", own_temp).unwrap().wait().unwrap().success());
        let temp = PathBuf::from(fs::read_to_string(exe.with_extension("ran")).unwrap());
        assert_eq!(temp == folder, own_temp, "{}", temp.display());
        assert!(fs::write(&exe, b"evil").is_err(), "held until the end");
        drop(i);
        assert!(!folder.exists());
    }
}

/// The real NSIS: that it starts from a held file, reads itself, unpacks and loads a plugin from the %TEMP% it's given, takes
/// `/D=` and `_?=` with spaces and other alphabets, and that its uninstaller runs in place. The script installs nothing:
/// it writes two notes into the test's folder. Needs `npx tauri build`'s NSIS:
/// `cargo test -p gachamod-setup -- --ignored the_real_nsis`
#[test]
#[ignore = "needs NSIS"]
fn the_real_nsis_runs_from_a_held_file() {
    let _one = sys::tests::starts();
    let makensis = sys::local_appdata().join(r"tauri\NSIS\makensis.exe");
    let d = tempfile::tempdir().unwrap();
    let script = d.path().join("stand-in.nsi");
    fs::write(&script, "\u{feff}Unicode true\nRequestExecutionLevel user\nSetCompressor /SOLID lzma\nName x\nOutFile stand-in.exe\nInstallDir \"placeholder\\x\"\nVIProductVersion 1.0.0.0\nVIAddVersionKey ProductName gachamod\nVIAddVersionKey FileVersion 1\n\
        !macro note file\nSystem::Call 'kernel32::GetCurrentProcessId()i.r1'\nFileOpen $0 \"$INSTDIR\\${file}\" w\nFileWriteUTF16LE $0 \"$EXEPATH|$TEMP|$PLUGINSDIR|$INSTDIR\"\nFileClose $0\n!macroend\n\
        Section\nSetOutPath $INSTDIR\n!insertmacro note in.txt\nWriteUninstaller \"$INSTDIR\\uninstall.exe\"\nSectionEnd\nSection Uninstall\n!insertmacro note un.txt\nSectionEnd\n").unwrap();
    let made = Command::new(&makensis).arg("/V2").arg(&script).output().unwrap();
    assert!(made.status.success(), "{}{}", String::from_utf8_lossy(&made.stdout), String::from_utf8_lossy(&made.stderr));
    let bytes = fs::read(d.path().join("stand-in.exe")).unwrap();
    let note = |p: PathBuf| -> Vec<String> {
        let b = fs::read(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
        String::from_utf16(&b.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).unwrap().split('|').map(String::from).collect()
    };
    for name in ["gachamod", "with a space", "Имя 名前 & 100% é"] {
        let dir = d.path().join(name);
        for own_temp in [false, true] {
            let i = Installer::save("gachamod_1.2.3_setup.exe", &bytes, UNPACK).unwrap();
            let folder = i.folder.as_ref().unwrap().path().to_path_buf();
            let mut nsis = i.start_quietly(&format!("/S /UPDATE /D={}", dir.display()), own_temp).unwrap();
            assert!(nsis.wait().unwrap().success(), "{name}");
            let got = note(dir.join("in.txt"));
            assert_eq!(Path::new(&got[0]), i.file.path());
            assert_eq!(Path::new(&got[1]) == folder, own_temp, "{}", got[1]);
            assert_eq!(Path::new(&got[2]).starts_with(&folder), own_temp, "plugins from {}", got[2]);
            assert_eq!(Path::new(&got[3]), dir);
        }
        assert_eq!(run_uninstaller(&dir, &format!("/S _?={}", dir.display())).unwrap(), Some(0));
        assert_eq!(Path::new(&note(dir.join("un.txt"))[3]), dir);
    }
}

/// The rules for files in src-tauri/windows/files.nsh, on the real NSIS: where a picked folder leads, whose a setup.exe is, and
/// what "Delete the application data" leaves. The script holds nothing else of gachamod's installer and touches no registry:
/// `cargo test -p gachamod-setup -- --ignored the_installers_own_rules`
#[test]
#[ignore = "needs NSIS"]
fn the_installers_own_rules() {
    let _one = sys::tests::starts();
    let d = tempfile::Builder::new().prefix("Имя 名前 & ").tempdir().unwrap();
    let at = |rel: &str| -> PathBuf { d.path().join(rel).components().collect() };
    let write = |rel: &str, b: &[u8]| { let p = at(rel); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, b).unwrap(); };
    let rules = Path::new(env!("CARGO_MANIFEST_DIR")).join(r"..\src-tauri\windows\files.nsh");
    let script = format!("\u{feff}Unicode true\nRequestExecutionLevel user\nName x\nOutFile s.exe\nInstallDir \"placeholder\\x\"\nVIProductVersion 1.0.0.0\n\
        VIAddVersionKey ProductName gachamod\nVIAddVersionKey FileDescription gachamod\nVIAddVersionKey FileVersion 1\nVIAddVersionKey LegalCopyright x\n!include LogicLib.nsh\n!include \"{}\"\n\
        !macro Say text\nReadEnvStr $R8 GM_OUT\nFileOpen $R9 $R8 w\nFileWriteUTF16LE $R9 \"${{text}}|$0$1$2$3$4\"\nFileClose $R9\n!macroend\n\
        !macro Marks\nStrCpy $0 a\nStrCpy $1 b\nStrCpy $2 c\nStrCpy $3 d\nStrCpy $4 e\n!macroend\n\
        Section\n!insertmacro Marks\n!insertmacro OwnFolder\nSetOutPath $INSTDIR\nWriteUninstaller \"$INSTDIR\\uninstall.exe\"\n!insertmacro Say \"$INSTDIR\"\nSectionEnd\n\
        Section Uninstall\n!insertmacro Marks\nReadEnvStr $R0 GM_DATA\n!insertmacro DeleteData $R0\nPop $R1\n!insertmacro IsOurs \"$INSTDIR\\uninstall.exe\"\nPop $R2\n!insertmacro IsOurs \"$INSTDIR\\setup.exe\"\nPop $R3\n\
        !insertmacro Say \"$R1|$R2|$R3\"\nSectionEnd\n", rules.display());
    fs::write(at("s.nsi"), script).unwrap();
    let made = Command::new(sys::local_appdata().join(r"tauri\NSIS\makensis.exe")).arg("/V2").arg("s.nsi").current_dir(d.path()).output().unwrap();
    assert!(made.status.success(), "{}{}", String::from_utf8_lossy(&made.stdout), String::from_utf8_lossy(&made.stderr));
    let run = |exe: &Path, args: &str, data: &Path| -> Vec<String> {
        assert!(Command::new(exe).raw_arg(args).env("GM_OUT", at("out")).env("GM_DATA", data).status().unwrap().success());
        let b = fs::read(at("out")).unwrap();
        String::from_utf16(&b.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).unwrap().split('|').map(String::from).collect()
    };

    let (ours, theirs) = (fs::read(at("s.exe")).unwrap(), fs::read(gacha_trust::windows_dir().join(r"System32\where.exe")).unwrap());
    for f in ["Downloads/setup.exe", "A Game/uninstall.exe", "Taken/gachamod/setup.exe", "Both/setup.exe"] { write(f, &theirs); }
    for f in ["Before/uninstall.exe", "Before/setup.exe"] { write(f, &ours); }
    for f in ["Before/gachamod.exe", "Both/gachamod.exe", "Notes/a.txt", "gachamod/a.txt"] { write(f, b"x"); }
    fs::create_dir(at("Empty")).unwrap();
    for (picked, goes) in [("Downloads", "Downloads/gachamod"), ("A Game", "A Game/gachamod"), ("Notes", "Notes/gachamod"), ("Empty", "Empty"), ("Not there yet", "Not there yet"),
        ("gachamod", "gachamod"), ("Before", "Before"), ("Taken", "Taken/gachamod/gachamod"), ("Both", "Both/gachamod")] {
        assert_eq!(files::install_dir(&at(picked)), at(goes), "setup's own rule for {picked}");
        assert_eq!(run(&at("s.exe"), &format!("/S /D={}", at(picked).display()), Path::new("")), [at(goes).to_string_lossy().into_owned(), "abcde".into()], "NSIS's for {picked}");
    }
    assert_eq!(fs::read(at("Downloads/setup.exe")).unwrap(), theirs);

    // the program NSIS makes says whose it is, to both
    assert!(files::ours(&at("Before/uninstall.exe")) && !files::ours(&at("Downloads/setup.exe")));
    assert_eq!(uninstaller(&at("Before")), Some(at("Before/uninstall.exe")));
    assert_eq!(uninstaller(&at("A Game")), None);
    let data = at("data");
    for f in ["Silver Palace/Mods/Bunny/a.pak", "Silver Palace/About this folder.txt", "Neverness to Everness/About this folder.txt", "trash/sp/1/a", "originals/Mods.txt", "gachamod.sqlite", "graphics/zzz/d3d11_reshade.dll", "graphics/reshade/a"] { write(&format!("data/{f}"), b"x"); }
    fs::create_dir(at("data/Neverness to Everness/Mods")).unwrap();
    let un = |dir: &str, data: &Path| run(&at(dir).join("uninstall.exe"), &format!("/S _?={}", at(dir).display()), data);
    assert_eq!(un("Before", &data), [format!("\r\n{}", at("data/Silver Palace/Mods").display()), "1".into(), "1".into(), "abcde".into()]);
    let mut left: Vec<_> = fs::read_dir(&data).unwrap().map(|e| e.unwrap().file_name()).collect();
    left.sort();
    assert_eq!(left, ["Silver Palace", "graphics"]);
    assert!(at("data/Silver Palace/Mods/Bunny/a.pak").is_file() && at("data/Silver Palace/About this folder.txt").is_file());
    write("Empty/setup.exe", &theirs);
    write("data2/trash/a", b"x");
    assert_eq!(un("Empty", &at("data2")), ["", "1", "0", "abcde"]);
    assert!(!at("data2").exists(), "without mods the folder goes whole");
}

/// Every build of the runtime there ever was in gachamod goes, and one that somebody else put there stays.
#[test]
fn silverium_leaves_the_game() {
    let builds: Vec<PathBuf> = fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../third-party/silverium")).unwrap().map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "asi")).collect();
    assert!(builds.len() >= 2);
    for b in builds {
        for (mine, stays) in [(r#"{"files":["winmm.dll","SilveriumRuntime.asi","SilveriumPatterns.json"]}"#, false), (r#"{"files":["winmm.dll"]}"#, true)] {
            let d = tempfile::tempdir().unwrap();
            let (data, win) = (d.path().join("data"), d.path().join(r"Game\SilverPalace\Binaries\Win64"));
            fs::create_dir_all(data.join("silverium")).unwrap();
            fs::create_dir_all(win.join("SilveriumMods")).unwrap();
            fs::write(data.join("silverium/in-game.txt"), win.to_string_lossy().as_bytes()).unwrap();
            fs::write(win.join("SilveriumMods/gachamod-silverium.json"), mine).unwrap();
            fs::File::create(win.join("winmm.dll")).unwrap().set_len(7_920_488).unwrap();
            fs::copy(&b, win.join("SilveriumRuntime.asi")).unwrap();
            fs::write(win.join("SilveriumPatterns.json"), "{}").unwrap();
            assert!(take_out_silverium(&data).is_empty());
            assert!(!win.join("winmm.dll").exists() && !win.join("SilveriumMods/gachamod-silverium.json").exists());
            for f in ["SilveriumRuntime.asi", "SilveriumPatterns.json"] { assert_eq!(win.join(f).exists(), stays, "{f} {}", b.display()); }
        }
    }
}

#[test]
fn anomaly_leaves_the_game_and_nothing_else_does() {
    let d = tempfile::tempdir().unwrap();
    let (data, win, other) = (d.path().join("data"), d.path().join(r"Game\HT\Binaries\Win64"), d.path().join("Documents"));
    for (at, note) in [(&win, true), (&other, true), (&d.path().join(r"Two\Binaries\Win64"), false)] {
        fs::create_dir_all(at.join("Anomaly/plugins/ModManager")).unwrap();
        fs::write(at.join("Anomaly/plugins/ModManager/plugin.dll"), "x").unwrap();
        fs::write(at.join("dwmapi.dll"), vec![0u8; 56_832]).unwrap();
        fs::write(at.join("HTGame.exe"), "the game").unwrap();
        if note { fs::write(at.join("Anomaly/gachamod.json"), "{}").unwrap(); }
    }
    fs::create_dir_all(data.join("anomaly")).unwrap();
    fs::write(data.join("anomaly/in-game.txt"), [&win, &other, &d.path().join(r"Two\Binaries\Win64"), &d.path().join("gone")].map(|p| p.to_string_lossy().into_owned()).join("\n")).unwrap();
    assert!(take_out_anomaly(&data).is_empty());
    assert!(!win.join("Anomaly").exists() && !win.join("dwmapi.dll").exists() && win.join("HTGame.exe").is_file());
    assert!(other.join("Anomaly").is_dir() && other.join("dwmapi.dll").is_file(), "not a game's folder");
    assert!(d.path().join(r"Two\Binaries\Win64\Anomaly").is_dir(), "the player's own");
    assert!(!data.join("anomaly/in-game.txt").exists());
    assert!(take_out_anomaly(&data).is_empty());
}

#[test]
fn programs_of_mods_leave_the_game_and_nothing_else_does() {
    use crate::code_guard as g;
    let d = tempfile::tempdir().unwrap();
    let (data, win) = (d.path().join("data"), d.path().join(r"Game\HT\Binaries\Win64"));
    fs::create_dir_all(data.join("programs")).unwrap();
    fs::create_dir_all(win.join("ue4ss/Mods/Theirs")).unwrap();
    for (f, b) in [("HTGame-Win64-Shipping.exe", "the game"), ("dwmapi.dll", "anomaly"), ("Hand.asi", "theirs"), ("ue4ss/Mods/Theirs/enabled.txt", "")] { fs::write(win.join(f), b).unwrap(); }
    let mut l = g::read(&win);
    for (f, of, code) in [("version.dll", "", true), (g::STARTER, "", true), ("ue4ss/UE4SS.dll", "", true), ("ue4ss/Mods/Clock/Scripts/main.lua", "clock", true), ("ue4ss/Mods/Clock/settings.txt", "clock", false), ("Gone.asi", "gone", true)] {
        l.files.insert(f.into(), g::Item { sha256: g::sha(b"ours"), code, of: of.into(), home: String::new() });
        g::put(&win, &mut l, f, b"ours").unwrap();
    }
    g::save(&win, &l).unwrap();
    // the player changed the settings, and another program has the name of one by now
    fs::write(win.join("ue4ss/Mods/Clock/settings.txt"), "mine").unwrap();
    fs::write(win.join("Gone.asi"), "somebody else's").unwrap();
    fs::write(data.join(g::PLACES), format!("{}\n{}", win.display(), d.path().join("Documents").display())).unwrap();
    assert!(take_out_programs(&data).is_empty());
    let mut left: Vec<String> = walkdir_names(&win);
    left.sort();
    assert_eq!(left, ["Gone.asi", "HTGame-Win64-Shipping.exe", "Hand.asi", "dwmapi.dll", "ue4ss/Mods/Theirs/enabled.txt"]);
    assert!(!data.join(g::PLACES).exists());
    assert!(take_out_programs(&data).is_empty());
}
fn walkdir_names(root: &Path) -> Vec<String> {
    fn into(d: &Path, root: &Path, out: &mut Vec<String>) {
        for p in fs::read_dir(d).unwrap().flatten().map(|e| e.path()) { if p.is_dir() { into(&p, root, out) } else { out.push(p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/")) } }
    }
    let mut out = Vec::new();
    into(root, root, &mut out);
    out
}

/// The owner's uninstall stopped at a game in Program Files (2026-12-27): a file that can't go is named, the others go, and a second try takes the rest.
#[test]
fn a_held_file_never_stops_an_uninstall() {
    use std::os::windows::fs::OpenOptionsExt;
    let tmp = tempfile::tempdir().unwrap();
    let (data, win) = (tmp.path().join("data"), tmp.path().join("Win64"));
    for d in [data.join("silverium"), win.join("SilveriumMods")] { std::fs::create_dir_all(d).unwrap(); }
    std::fs::write(data.join("silverium/in-game.txt"), win.display().to_string()).unwrap();
    std::fs::write(win.join("SilveriumMods/gachamod-silverium.json"), r#"{"files":["winmm.dll","SilveriumRuntime.asi"]}"#).unwrap();
    for (n, size) in [("winmm.dll", 7_920_488), ("SilveriumRuntime.asi", 683_520)] { std::fs::File::create(win.join(n)).unwrap().set_len(size).unwrap(); }
    let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(win.join("winmm.dll")).unwrap();
    assert_eq!(take_out_silverium(&data), [win.join("winmm.dll").display().to_string()]);
    assert!(!win.join("SilveriumRuntime.asi").exists() && win.join("SilveriumMods/gachamod-silverium.json").exists());
    drop(held);
    assert!(take_out_silverium(&data).is_empty() && !win.join("winmm.dll").exists());
}
