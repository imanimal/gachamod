use super::*;

const LIST: &str = "\u{feff}[00]\nEnabled=1\nRequired=1\nPackageName=Standard effects\nPackageDescription=A small set\nDownloadUrl=https://github.com/crosire/reshade-shaders/archive/slim.zip\nRepositoryUrl=https://github.com/crosire/reshade-shaders/tree/slim\nEffectFiles=A.fx,B.fx\n\n[01]\nPackageName=Legacy effects\nDownloadUrl=https://github.com/crosire/reshade-shaders/archive/legacy.zip\nEffectFiles=C.fx\n[02]\nPackageName=Elsewhere\nDownloadUrl=https://example.com/x.zip\n[03]\nPackageName=Up\nDownloadUrl=https://github.com/../../x/archive/x.zip\n";

#[test]
fn the_effect_list_is_read_like_its_own_installer_does() {
    let p = parse_packs(LIST);
    assert_eq!(p.iter().map(|p| (p.id.as_str(), p.name.as_str(), p.effects, p.standard)).collect::<Vec<_>>(),
        [("crosire~reshade-shaders", "Standard effects", 2, true), ("crosire~reshade-shaders~legacy", "Legacy effects", 1, false)], "only GitHub, and no way out of the folder");
}

#[test]
fn settings_that_dont_read_as_text_arent_taken_for_none() {
    let d = tempfile::tempdir().unwrap();
    let ini = make_home(d.path(), "sp").unwrap().join("ReShade.ini");
    // one byte that isn't UTF-8
    std::fs::write(&ini, b"[INPUT]\r\nKeyOverlay=45,0,0,0\r\n; f\xfcr mich\r\n").unwrap();
    make_home(d.path(), "sp").unwrap();
    assert!(std::fs::read_to_string(&ini).unwrap().contains("KeyOverlay=45,0,0,0"));
    #[cfg(windows)]
    {
        let held = crate::xxmi::hold(&ini);
        let r = make_home(d.path(), "sp");
        drop(held);
        assert!(r.is_err());
        assert!(std::fs::read_to_string(&ini).unwrap().contains("KeyOverlay=45,0,0,0"));
    }
}

#[test]
fn one_setting_changes_and_the_rest_stays() {
    let t = "[GENERAL]\r\nA=1\r\npresetpath=x\r\n\r\n[INPUT]\r\nKeyOverlay=1\r\n";
    assert_eq!(set_key(t, "GENERAL", "PresetPath", "y"), "[GENERAL]\r\nA=1\r\nPresetPath=y\r\n\r\n[INPUT]\r\nKeyOverlay=1\r\n");
    assert_eq!(set_key(t, "GENERAL", "New", "2"), "[GENERAL]\r\nA=1\r\npresetpath=x\r\nNew=2\r\n\r\n[INPUT]\r\nKeyOverlay=1\r\n");
    assert_eq!(set_key(t, "INPUT", "B", "3"), "[GENERAL]\r\nA=1\r\npresetpath=x\r\n\r\n[INPUT]\r\nKeyOverlay=1\r\nB=3\r\n");
    assert_eq!(set_key("", "INSTALL", "BasePath", "C:\\x"), "[INSTALL]\nBasePath=C:\\x\n");
    assert_eq!((key_of(t, "general", "PresetPath").as_deref(), key_of(t, "INPUT", "A")), (Some("x"), None));
}

fn zipped(files: &[(&str, &str)]) -> Vec<u8> {
    use std::io::Write;
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (n, b) in files { z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap(); z.write_all(b.as_bytes()).unwrap(); }
    z.finish().unwrap().into_inner()
}

#[test]
fn only_effects_come_out_of_a_pack() {
    let d = tempfile::tempdir().unwrap();
    let to = d.path().join("effects").join("a~b");
    unpack(zipped(&[("b-main/Shaders/X.fx", "x"), ("b-main/Shaders/X.fxh", "h"), ("b-main/Textures/n.png", "p"), ("b-main/setup.exe", "no"), ("b-main/README.md", "no"), ("../../evil.fx", "no"), ("b-main/Shaders/Template.fx", "no")]), &to, &["template.fx".into()]).unwrap();
    assert!(!to.join("Shaders/Template.fx").exists());
    assert!(to.join("Shaders/X.fx").is_file() && to.join("Textures/n.png").is_file() && !to.join("setup.exe").exists() && !to.join("README.md").exists());
    assert!(!d.path().join("evil.fx").exists() && !d.path().parent().unwrap().join("evil.fx").exists());
    assert!(unpack(zipped(&[("b/readme.txt", "x")]), &d.path().join("effects/none"), &[]).is_err());
    drop_pack(d.path(), "../x").unwrap_err();
}

/// Everything the two need, made up.
fn ready(data: &Path) {
    std::fs::create_dir_all(root(data).join("reshade")).unwrap();
    std::fs::write(reshade_dll(data), "reshade").unwrap();
    for (f, _) in OPTI_FILES { let p = opti_dir(data).join(f); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, *f).unwrap(); }
    std::fs::write(opti_dir(data).join("OptiScaler.ini"), "[Plugins]\nLoadReshade=auto\n[Menu]\nScale=1\n").unwrap();
}

#[test]
fn settings_and_presets_outlive_the_games_folder() {
    let d = tempfile::tempdir().unwrap();
    let (data, win) = (d.path().join("data"), d.path().join("Binaries").join("Win64"));
    std::fs::create_dir_all(&win).unwrap();
    ready(&data);
    let go = |r: bool, o: bool| { bring_settings_home(&data, "sp", &win); let f: Vec<File> = wanted(&data, "sp", &win, r, o).unwrap().into_iter().map(|f| { assert_eq!(f.sha.is_none(), f.settings, "every program has to be the checked one"); File { sha: None, ..f } }).collect(); if f.is_empty() { files::take(&data, "sp.graphics"); } else { files::put(&data, "sp.graphics", &f).unwrap(); } };
    let read = |n: &str| std::fs::read_to_string(win.join(n)).ok();

    go(true, false);
    assert_eq!(read("dxgi.dll").as_deref(), Some("reshade"));
    assert_eq!(read("ReShade.ini").unwrap(), format!("[INSTALL]\nBasePath={}\n", home(&data, "sp").display()));
    let ini = home(&data, "sp").join("ReShade.ini");
    assert!(key_of(&std::fs::read_to_string(&ini).unwrap(), "GENERAL", "EffectSearchPaths").unwrap().ends_with("effects\\**"));
    // what the player sets in the game stays when it's set up again
    std::fs::write(&ini, set_key(&std::fs::read_to_string(&ini).unwrap(), "INPUT", "KeyOverlay", "45,0,0,0")).unwrap();

    // both: OptiScaler is the one the game loads, and it loads ReShade
    go(true, true);
    assert_eq!((read("dxgi.dll").as_deref(), read("ReShade64.dll").as_deref()), (Some("OptiScaler.dll"), Some("reshade")));
    assert!(read("OptiScaler.ini").unwrap().contains("LoadReshade=true") && win.join("D3D12_Optiscaler").join("D3D12Core.dll").is_file());
    assert!(std::fs::read_to_string(&ini).unwrap().contains("KeyOverlay=45,0,0,0"));

    // OptiScaler saved the player's settings beside the game, then a launcher cleaned the folder after the next start
    let _ = std::fs::remove_file(win.join("OptiScaler.ini"));
    std::thread::sleep(std::time::Duration::from_millis(30));
    std::fs::write(win.join("OptiScaler.ini"), "[Plugins]\nLoadReshade=true\n[Menu]\nScale=2\n").unwrap();
    go(false, true);
    assert!(read("OptiScaler.ini").unwrap().contains("Scale=2") && read("OptiScaler.ini").unwrap().contains("LoadReshade=false"));
    assert!(read("ReShade64.dll").is_none() && read("ReShade.ini").is_none());

    go(false, false);
    assert_eq!(std::fs::read_dir(&win).unwrap().count(), 0, "nothing is left in the game's folder");
    assert!(std::fs::read_to_string(home(&data, "sp").join("OptiScaler.ini")).unwrap().contains("Scale=2"));
}

#[test]
fn a_preset_comes_in_and_is_used() {
    let d = tempfile::tempdir().unwrap();
    let from = d.path().join("Warm: nights.ini".replace(':', ""));
    std::fs::write(&from, "Techniques=Vibrance@Vibrance.fx\n").unwrap();
    assert_eq!(add_preset(d.path(), "zzz", &from).unwrap(), "Warm nights");
    assert_eq!(add_preset(d.path(), "zzz", &from).unwrap(), "Warm nights", "the same one twice is one");
    std::fs::write(&from, "Techniques=CAS@CAS.fx\n").unwrap();
    assert_eq!(add_preset(d.path(), "zzz", &from).unwrap(), "Warm nights 2");
    assert_eq!(presets(&home(d.path(), "zzz")), [Preset { name: "My look".into(), on: false }, Preset { name: "Warm nights".into(), on: false }, Preset { name: "Warm nights 2".into(), on: true }]);
    // a download with two and a file that is something else
    use_preset(d.path(), "zzz", "My look").unwrap();
    assert!(presets(&home(d.path(), "zzz"))[0].on);
    std::fs::write(&from, "[Constants]\nglobal $x\n").unwrap();
    assert!(add_preset(d.path(), "zzz", &from).is_err());
}

#[test]
fn xxmis_list_is_read_line_by_line() {
    let f = Path::new(r"C:\Users\a\gachamod\graphics\zzz\d3d11_reshade.dll");
    assert!(lists("C:\\x\\other.dll\n\"c:/users/a/gachamod/graphics/zzz/D3D11_reshade.dll\"\n", f) && !lists("C:\\x\\other.dll", f) && !lists("", f));
}

#[test]
fn which_games_can_have_what() {
    assert_eq!((way("sp"), way("nte"), way("zzz"), way("gi")), (Some(Way::Folder), Some(Way::Folder), Some(Way::Xxmi), Some(Way::Xxmi)));
    assert!(scales("sp") && !scales("zzz") && way("nowhere").is_none());
}

/// The real downloads, from the addresses above (75 MB).
#[tokio::test]
#[ignore]
async fn the_real_files_are_the_ones_that_were_checked() {
    let d = tempfile::tempdir().unwrap();
    let http = crate::http_client().unwrap();
    get_reshade(&http, d.path(), |_, _| {}).await.unwrap();
    get_opti(&http, d.path(), |_, _| {}).await.unwrap();
    assert!(std::fs::metadata(reshade_dll(d.path())).unwrap().len() > 5_000_000 && OPTI_FILES.iter().all(|(f, _)| opti_dir(d.path()).join(f).is_file()));
    let all = packs(&http, d.path()).await.unwrap();
    assert!(all.len() > 30 && all[0].standard);
    get_pack(&http, d.path(), &all[0].id, |_, _| {}).await.unwrap();
    assert!(packs(&http, d.path()).await.unwrap()[0].have);
}

/// The two packs a first turn-on brings (180 KB), and that taking one out is for good.
#[tokio::test]
#[ignore]
async fn the_first_effects_are_the_ones_its_installer_ticks() {
    let d = tempfile::tempdir().unwrap();
    let http = crate::http_client().unwrap();
    first_packs(&http, d.path()).await;
    let have: Vec<Pack> = packs(&http, d.path()).await.unwrap().into_iter().filter(|p| p.have).collect();
    assert!(have.len() >= 2 && have.iter().all(|p| p.standard), "{have:?}");
    drop_pack(d.path(), &have[1].id).unwrap();
    first_packs(&http, d.path()).await;
    assert_eq!(packs(&http, d.path()).await.unwrap().iter().filter(|p| p.have).count(), have.len() - 1);
}

#[test]
fn its_log_says_whether_it_came_up() {
    let d = tempfile::tempdir().unwrap();
    let (log, ago) = (d.path().join("ReShade.log"), |s: u64| std::time::SystemTime::now() - std::time::Duration::from_secs(s));
    assert_eq!((came_up(&log, ago(10)), came_up(&log, ago(200))), (None, Some(false)));
    std::fs::write(&log, "x").unwrap();
    assert_eq!(came_up(&log, ago(10)), Some(true));
    // the log of an earlier game
    std::fs::File::options().write(true).open(&log).unwrap().set_modified(ago(500)).unwrap();
    assert_eq!(came_up(&log, ago(200)), Some(false));
}

#[test]
fn xxmis_switch_is_only_ours_when_nothing_else_is_listed() {
    let f = Path::new(r"C:\d\graphics\zzz\d3d11_reshade.dll");
    assert!(only("C:/d/graphics/zzz/d3d11_reshade.dll\r\n\n", f));
    assert!(!only("", f) && !only("C:\\d\\graphics\\zzz\\d3d11_reshade.dll\nC:\\other.dll", f));
}
