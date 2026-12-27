use super::*;
use crate::fixtures::{set, utoc};
use checks::problems;
use std::fs;

struct Tmp(PathBuf);
impl Tmp {
    fn new(tag: &str) -> Tmp {
        let d = std::env::temp_dir().join(format!("gachamod-paks-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        Tmp(d)
    }
    fn file(&self, rel: &str, body: impl AsRef<[u8]>) -> PathBuf {
        let p = self.0.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, body).unwrap();
        p
    }
    /// A mod folder with one set that changes these files.
    fn set(&self, dir: &str, stem: &str, files: &[&str]) -> PathBuf {
        self.file(&format!("{dir}/{stem}.utoc"), utoc(files));
        self.file(&format!("{dir}/{stem}.ucas"), files.join("\n"));
        self.file(&format!("{dir}/{stem}.pak"), empty_pak());
        self.0.join(dir)
    }
    /// A mod folder with one whole set: files with the ones each brings along.
    fn whole(&self, dir: &str, stem: &str, files: &[(&str, &[&str])]) -> PathBuf {
        let (table, data) = set(files);
        self.file(&format!("{dir}/{stem}.utoc"), table);
        self.file(&format!("{dir}/{stem}.ucas"), data);
        self.file(&format!("{dir}/{stem}.pak"), empty_pak());
        self.0.join(dir)
    }
    fn game(&self) -> PathBuf { let g = self.0.join("game"); fs::create_dir_all(g.join("Content/Paks")).unwrap(); g }
    fn there(&self) -> Vec<String> {
        let mut v: Vec<String> = fs::read_dir(target(&self.0.join("game"))).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        v.sort();
        v
    }
}
impl Drop for Tmp { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

const BODY: &str = "SilverPalace/Content/ArtRes/CharRes/Hero/Munin/Default/Role/Textures/T_Body.uasset";
const HAT: &str = "SilverPalace/Content/ArtRes/CharRes/Hero/Munin/Default/Role/Textures/T_Hat.uasset";
const UID: &str = "SilverPalace/Content/UI/UMG_Uid.uasset";

#[test]
fn a_set_says_what_it_changes() {
    let t = Tmp::new("read");
    let c = read_utoc(&t.file("a.utoc", utoc(&[BODY, UID]))).unwrap();
    let mut files = c.files.clone();
    files.sort();
    assert_eq!(files, [BODY, UID]);
    // the chunk that describes the set isn't something it changes
    assert_eq!(c.ids.len(), 2);
    assert_eq!(hero(c.files.iter()), Some("Munin".into()));
    assert_eq!(hero([UID.to_string()].iter()), None);
    let both = [BODY.to_string(), BODY.replace("Munin", "Alf")];
    assert_eq!(hero(both.iter()), None);
}

#[test]
fn a_damaged_table_never_hurts() {
    let t = Tmp::new("bad");
    let whole = utoc(&[BODY, HAT, UID]);
    for cut in (0..whole.len()).step_by(7) { let _ = read_utoc(&t.file("cut.utoc", &whole[..cut])); }
    // every number in it, set to the largest there is
    for at in (20..whole.len() - 4).step_by(4) {
        let mut b = whole.clone();
        b[at..at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        let _ = read_utoc(&t.file("big.utoc", &b));
        b[at..at + 4].copy_from_slice(&1u32.to_le_bytes());
        let _ = read_utoc(&t.file("one.utoc", &b));
    }
    let pak = empty_pak();
    for at in 0..pak.len() - 4 {
        let mut b = pak.clone();
        b[at..at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        let _ = read_pak(&t.file("big.pak", &b));
    }
}

#[test]
fn the_empty_pak_is_one_the_game_reads() {
    let t = Tmp::new("empty");
    assert_eq!(empty_pak().len(), 347);
    assert_eq!(read_pak(&t.file("a.pak", empty_pak())), Some(Contents::default()));
}

#[test]
fn the_games_folder_follows_the_mods() {
    let t = Tmp::new("sync");
    let (game, munin, uid) = (t.game(), t.set("lib/Munin", "Munin_99_P", &[BODY]), t.set("lib/Uid", "Uid_99_P", &[UID]));
    // nothing on: the game's folder isn't touched
    assert_eq!(apply(&game, &[]).unwrap(), Synced::default());
    assert!(!game.join("Mods").exists());

    assert_eq!(apply(&game, &[munin.clone(), uid.clone()]).unwrap().added, 6);
    assert_eq!(t.there(), ["Munin_99_P.pak", "Munin_99_P.ucas", "Munin_99_P.utoc", "Uid_99_P.pak", "Uid_99_P.ucas", "Uid_99_P.utoc"]);
    assert!(plugin_dir(&game).join("SpLocalContent.uplugin").is_file());
    // the same again does nothing
    assert_eq!(apply(&game, &[munin.clone(), uid.clone()]).unwrap(), Synced::default());

    // somebody else's file stays, whatever goes
    fs::write(target(&game).join("ByHand_P.pak"), b"theirs").unwrap();
    assert_eq!(apply(&game, &[uid.clone()]).unwrap(), Synced { removed: 3, ..Default::default() });
    assert_eq!(apply(&game, &[]).unwrap().removed, 3);
    assert_eq!(t.there(), ["ByHand_P.pak"]);
    assert!(plugin_dir(&game).join("SpLocalContent.uplugin").is_file(), "their mod still needs it");
    // the library is as it was
    assert!(munin.join("Munin_99_P.ucas").is_file() && uid.join("Uid_99_P.utoc").is_file());

    fs::remove_file(target(&game).join("ByHand_P.pak")).unwrap();
    apply(&game, &[uid]).unwrap();
    apply(&game, &[]).unwrap();
    assert!(!game.join("Mods").exists(), "nothing of gachamod's is left");
}

#[test]
fn an_update_and_a_changed_file() {
    let t = Tmp::new("update");
    let (game, m) = (t.game(), t.set("lib/Munin", "Munin_99_P", &[BODY]));
    apply(&game, &[m.clone()]).unwrap();
    // the mod's files are new ones now
    fs::remove_dir_all(&m).unwrap();
    t.set("lib/Munin", "Munin_99_P", &[BODY, HAT]);
    assert_eq!(apply(&game, &[m.clone()]).unwrap().busy, 0);
    assert_eq!(fs::read(target(&game).join("Munin_99_P.ucas")).unwrap(), fs::read(m.join("Munin_99_P.ucas")).unwrap());
    // a file somebody put in its place isn't gachamod's any more
    let theirs = target(&game).join("Munin_99_P.ucas");
    fs::remove_file(&theirs).unwrap();
    fs::write(&theirs, b"another mod's data, of another size").unwrap();
    apply(&game, &[]).unwrap();
    assert_eq!(t.there(), ["Munin_99_P.ucas"]);
}

#[test]
fn two_mods_with_one_name_and_a_set_without_its_pak() {
    let t = Tmp::new("names");
    let (game, a, b) = (t.game(), t.set("lib/A", "Munin_P", &[BODY]), t.set("lib/B", "munin_P", &[HAT]));
    fs::remove_file(b.join("munin_P.pak")).unwrap();
    // switched off inside the mod
    t.set("lib/A/DISABLED Hat", "Hat_P", &[HAT]);
    apply(&game, &[a, b]).unwrap();
    assert_eq!(t.there(), ["2_munin_P.pak", "2_munin_P.ucas", "2_munin_P.utoc", "Munin_P.pak", "Munin_P.ucas", "Munin_P.utoc"]);
    assert_eq!(fs::read(target(&game).join("2_munin_P.pak")).unwrap(), empty_pak());
    assert_eq!(apply(&game, &[]).unwrap().removed, 6);
}

#[test]
fn a_copy_keeps_its_time() {
    let t = Tmp::new("copy");
    let from = t.file("a.ucas", b"data");
    fs::File::options().write(true).open(&from).unwrap().set_modified(UNIX_EPOCH + Duration::from_secs(1_700_000_000)).unwrap();
    // a link can't be made over a file that is there, which sends it down the way of a copy
    let to = t.file("b.ucas", b"old");
    put(&from, &to).unwrap();
    assert_eq!(fs::read(&to).unwrap(), b"data");
    assert_eq!(stamp(&fs::metadata(&to).unwrap()), stamp(&fs::metadata(&from).unwrap()));
}

#[test]
fn archives_come_into_shape() {
    let t = Tmp::new("tidy");
    t.set("a/Mods/SpLocalContent/Content/Paks/WindowsClient", "Fix_99_P", &[UID]);
    t.file("a/Mods/SpLocalContent/SpLocalContent.uplugin", b"{}");
    t.file("a/mod.json", b"{\"Name\": \"Clear picture\", \"Version\": \"1.2\", \"Icon\": \"\"}");
    assert_eq!(tidy(&t.0.join("a")), About { name: Some("Clear picture".into()), version: Some("1.2".into()) });
    assert!(t.0.join("a/Fix_99_P.utoc").is_file() && !t.0.join("a/Mods").exists());

    // turned off by Aurora Launcher before it was packed
    let b = t.set("b/Menu", "Menu_98_P", &[BODY]);
    fs::rename(b.join("Menu_98_P.pak"), b.join("Menu_98_P.pak.disabled")).unwrap();
    tidy(&t.0.join("b"));
    assert!(b.join("Menu_98_P.pak").is_file() && b.join("Menu_98_P.utoc").is_file());
    assert_eq!(off_name("notes.txt.disabled"), None);
}

/// The folder can be the only one there is (an import that moves): what lies around the set stays or comes up with it.
#[test]
fn coming_into_shape_deletes_no_file() {
    let t = Tmp::new("tidy-rest");
    t.set("a/HT/Content/Paks/~mods/Bunny", "Bunny_P", &[COAT]);
    for f in ["HT/Content/Paks/~mods/picture.png", "HT/read me.txt", "HT/Binaries/Win64/Extra.asi", "HT/Binaries/Win64/notes/a.txt", "read me.txt"] { t.file(&format!("a/{f}"), f); }
    fs::create_dir_all(t.0.join("a/HT/Content/Empty")).unwrap();
    tidy(&t.0.join("a"));
    // a name that is taken already stays where it is
    assert_eq!(listed(&t.0.join("a")), ["Bunny/Bunny_P.pak", "Bunny/Bunny_P.ucas", "Bunny/Bunny_P.utoc", "HT/Binaries/Win64/Extra.asi", "HT/Binaries/Win64/notes/a.txt", "HT/read me.txt", "picture.png", "read me.txt"]);
    assert!(!t.0.join("a/HT/Content").exists());
}

fn said(dir: &Path, game: &str) -> Vec<String> { problems(dir, game).into_iter().map(|p| p.detail).collect() }

#[test]
fn half_a_set_is_a_problem() {
    let t = Tmp::new("half");
    let m = t.set("Munin", "Munin_P", &[BODY]);
    assert!(said(&m, "sp").is_empty());
    fs::remove_file(m.join("Munin_P.ucas")).unwrap();
    assert_eq!(said(&m, "sp"), ["Munin_P.ucas isn't there, so the game can't load this mod. Install it again"]);
}

const MODEL: &str = "HT/Content/Characters/Player/051_female/player_051_female_skin.uasset";
const OTHER_MODEL: &str = "HT/Content/Characters/Player/051_female_nighty/player_051_female_nighty_skin.uasset";
const SWORD: &str = "HT/Content/Characters/Player/051_female/player_051_weapon/player_051_weapon_skin.uasset";
const SIZE: &str = "HT/Content/Characters/Player/051_female/ABP_MyCharacter.uasset";
const GAMES_TEXTURE: &str = "HT/Content/Characters/Player/051_female/ter/T_player_051_female_1_d.uasset";
const GAMES_MATERIAL: &str = "HT/Content/Characters/Player/051_female/ter/MI_player_051_female_1.uasset";
const OWN_MATERIAL: &str = "HT/Content/Characters/Player/coat/MI_Coat.uasset";
const OWN_TEXTURE: &str = "HT/Content/Characters/Player/coat/T_Coat.uasset";
const LEFTOVER: &str = "HT/Content/Characters/Player/coat/MI_Leftover.uasset";
/// A model with a material and a texture of its own, and a material nothing uses, as authors leave them in.
const OWN: &[(&str, &[&str])] = &[(MODEL, &[OWN_MATERIAL]), (OWN_MATERIAL, &[OWN_TEXTURE]), (OWN_TEXTURE, &[]), (LEFTOVER, &[OWN_TEXTURE])];

/// An archive with three swords and two versions of a body, and beside them a set that only makes her bigger.
fn with_versions(t: &Tmp, dir: &str) -> PathBuf {
    t.whole(&format!("{dir}/0 - Main"), "CoatNoMask_P", OWN);
    t.whole(&format!("{dir}/0 - Main"), "Coat_P", OWN);
    t.whole(&format!("{dir}/0 - Main"), "Coat_Size89_P", &[(SIZE, &["Engine/Content/Skeleton.uasset"])]);
    for s in ["Sword_Long_P", "Sword_Big_P", "Sword_Small_P"] { t.whole(&format!("{dir}/1 - Sword"), s, &[(SWORD, &[OWN_MATERIAL]), (OWN_MATERIAL, &[OWN_TEXTURE]), (OWN_TEXTURE, &[])]); }
    t.0.join(dir)
}
fn laid(m: &Path) -> Vec<String> { lay_out(&all_on(&[m.to_path_buf()]), false).0.into_keys().filter_map(|n| n.strip_suffix(".utoc").map(str::to_string)).collect() }

#[test]
fn only_one_version_goes_into_the_game() {
    let t = Tmp::new("versions");
    let m = with_versions(&t, "Coat");
    assert_eq!(laid(&m), ["Coat_P", "Coat_Size89_P", "Sword_Big_P"]);
    let found = problems(&m, "nte");
    assert_eq!(found.iter().map(|p| (p.kind.as_str(), p.severity.as_str(), p.detail.as_str())).collect::<Vec<_>>(), [
        ("versions", "warn", "This mod has 2 versions of the same thing, and only one can show: Coat_P and CoatNoMask_P. The game gets Coat_P until you pick one"),
        ("versions", "warn", "This mod has 3 versions of the same thing, and only one can show: Sword_Big_P, Sword_Long_P, and Sword_Small_P. The game gets Sword_Big_P until you pick one")]);
    // which choice is which, by the files they replace
    assert_eq!(found.iter().map(|p| p.fix.as_ref().unwrap().to.as_deref()).collect::<Vec<_>>(), [Some("outfit"), Some("weapon")]);
    let fix = found[0].fix.as_ref().unwrap();
    assert_eq!((fix.kind.as_str(), fix.ini.as_deref(), fix.inis.as_slice()), ("version", Some("0 - Main/Coat_P"), &["0 - Main/Coat_P".to_string(), "0 - Main/CoatNoMask_P".into()][..]));

    // the player picks, and picks again
    let sidecar = |versions: &[&str]| crate::library::write_sidecar(&m, &crate::model::Sidecar { id: "a".into(), versions: versions.iter().map(|v| v.to_string()).collect(), ..Default::default() }).unwrap();
    sidecar(&["0 - Main/CoatNoMask_P", "1 - Sword/Sword_Small_P"]);
    assert_eq!(laid(&m), ["CoatNoMask_P", "Coat_Size89_P", "Sword_Small_P"]);
    let found = problems(&m, "nte");
    assert!(found.iter().all(|p| p.severity == "info"));
    assert_eq!(found[0].detail, "This mod has 2 versions of the same thing: CoatNoMask_P and Coat_P. You picked CoatNoMask_P");
    // the author's main one, whatever the others are called
    let main = t.0.join("Main");
    t.whole("Main/A white one", "Coat_P", OWN);
    t.whole("Main/Main file", "Coat_P", OWN);
    assert_eq!(lay_out(&all_on(&[main.clone()]), false).0["Coat_P.utoc"], Source::File(main.join("Main file/Coat_P.utoc")));
}

/// Sets that belong on together: other models with the same textures, layers with numbers, and what can't be read.
#[test]
fn sets_that_belong_together_all_go_in() {
    let t = Tmp::new("together");
    let day = t.whole("Dress", "Dress_P", OWN);
    t.whole("Dress", "Dress_Nighty_P", &[(OTHER_MODEL, &[OWN_MATERIAL]), (OWN_MATERIAL, &[OWN_TEXTURE]), (OWN_TEXTURE, &[]), (LEFTOVER, &[OWN_TEXTURE])]);
    assert_eq!((laid(&day).len(), said(&day, "nte").len()), (2, 0));
    let layers = t.whole("Wardrobe", "Base_99_P", OWN);
    t.whole("Wardrobe", "Waist_114_P", OWN);
    assert_eq!((laid(&layers).len(), said(&layers, "nte").len()), (2, 0));
    // another shape for the coat, with the material of the first
    let shape = t.whole("Shape", "Coat_P", OWN);
    t.whole("Shape", "Coat_Slim_P", &[(MODEL, &[OWN_MATERIAL])]);
    assert_eq!((laid(&shape).len(), said(&shape, "nte").len()), (2, 0));
    let textures = t.whole("Skin", "Dark_P", &[(GAMES_TEXTURE, &[])]);
    t.whole("Skin", "Light_P", &[(GAMES_TEXTURE, &[])]);
    assert_eq!((laid(&textures).len(), said(&textures, "nte").len()), (2, 0));
    // sets of which only the names are known
    let old = t.set("Old", "One_P", &[MODEL]);
    t.set("Old", "Two_P", &[MODEL]);
    assert_eq!((laid(&old).len(), said(&old, "nte").len()), (2, 0));
}

#[test]
fn a_damaged_set_is_told_and_never_hurts() {
    let t = Tmp::new("cut");
    let m = t.whole("Coat", "Coat_P", OWN);
    assert!(said(&m, "nte").is_empty());
    let (table, data) = (fs::read(m.join("Coat_P.utoc")).unwrap(), fs::read(m.join("Coat_P.ucas")).unwrap());
    // one that is a little longer than it has to be is fine
    t.file("Coat/Coat_P.ucas", [&data[..], &[0; 16]].concat());
    assert!(said(&m, "nte").is_empty());
    t.file("Coat/Coat_P.ucas", &data[..data.len() - 1]);
    assert_eq!(said(&m, "nte"), ["Coat_P.ucas is only partly there, so the game can't load this mod. Install it again"]);
    t.file("Coat/Coat_P.ucas", &data);
    for len in [0, 100, table.len() - 1] {
        t.file("Coat/Coat_P.utoc", &table[..len]);
        assert_eq!(said(&m, "nte"), ["Coat_P.utoc is only partly there, so the game can't load this mod. Install it again"], "{len}");
    }
    t.file("Coat/Coat_P.utoc", &table);
    t.file("Coat/Coat_P.pak", b"");
    assert_eq!(said(&m, "nte"), ["Coat_P.pak is only partly there, so the game can't load this mod. Install it again"]);
    // whatever the set's own list says
    let read = |b: &[u8]| read_utoc(&{ t.file("Bad/Bad_P.ucas", b); t.file("Bad/Bad_P.utoc", &table) }).map(|c| (c.inside.main.len(), c.inside.lone_textures));
    assert_eq!(read(&data), Some((1, false)));
    let list = data.len() - (20 + OWN.len() * 24 + 4 + 3 * 8);
    for at in (list..data.len() - 4).step_by(4) {
        for x in [u32::MAX, 0, 1, 1 << 30] { let mut b = data.clone(); b[at..at + 4].copy_from_slice(&x.to_le_bytes()); let _ = read(&b); }
    }
}

#[test]
fn a_mod_for_another_game_or_a_newer_engine() {
    let t = Tmp::new("other");
    let (theirs, ours) = (t.whole("Coat", "Coat_P", OWN), t.set("Munin", "Munin_P", &[BODY]));
    assert_eq!(said(&theirs, "sp"), ["This mod is for Neverness to Everness, so it does nothing in Silver Palace"]);
    assert_eq!(said(&ours, "nte"), ["This mod is for Silver Palace, so it does nothing in Neverness to Everness"]);
    let engine = t.set("Font", "Font_P", &["Engine/Content/EngineFonts/Roboto.uasset"]);
    for (m, g) in [(&theirs, "nte"), (&ours, "sp"), (&engine, "sp"), (&engine, "nte"), (&ours, "")] { assert!(said(m, g).is_empty(), "{g}"); }
    // the game's own tables say what it can read. A project of its own name, since every test shares what is known
    let table = |v: u8| { let mut b = utoc(&["Newtest/Content/A.uasset"]); b[16] = v; b };
    let game = t.0.join("Newtest");
    t.file("Newtest/Content/Paks/global.utoc", table(7));
    checks::note_game(&game, Some(1));
    let new = |v: u8| { let m = t.set(&format!("New{v}"), "New_P", &[UID]); t.file(&format!("New{v}/New_P.utoc"), table(v)); m };
    for v in [6, 7] { assert!(said(&new(v), "sp").is_empty(), "{v}"); }
    assert_eq!(said(&new(8), "sp"), ["New_P.utoc was made for a newer Unreal Engine than this game has, so the game can't load it. The mod's page may have another file"]);
}

#[test]
fn a_mod_without_sets_and_one_that_is_all_off() {
    let t = Tmp::new("none");
    t.file("Empty/mod.ini", "[TextureOverrideBody]\nhash = 11111111\n");
    assert_eq!(said(&t.0.join("Empty"), "sp"), ["This mod has no .pak or .utoc file, so the game loads nothing from it"]);
    t.set("Off/DISABLED Coat", "Coat_P", &[BODY]);
    assert!(said(&t.0.join("Off"), "sp").is_empty());
}

/// A model that uses the game's materials, whose textures the mod replaces, keeps the old ones in the running game.
#[test]
fn textures_the_games_materials_use_wait_for_the_next_start() {
    let t = Tmp::new("waits");
    let entry = |dir: PathBuf, enabled: bool| crate::model::ModEntry { id: dir.file_name().unwrap().to_string_lossy().into_owned(), path: dir.to_string_lossy().into_owned(), enabled, ..Default::default() };
    let bare = t.whole("Bare", "Bare_P", &[(MODEL, &[GAMES_MATERIAL]), (GAMES_TEXTURE, &[])]);
    let own = t.whole("Own", "Own_P", OWN);
    let shape = t.whole("Shape", "Shape_P", &[(MODEL, &[GAMES_MATERIAL])]);
    let (off, on) = (|d: &PathBuf| entry(d.clone(), false), |d: &PathBuf| entry(d.clone(), true));
    assert!(checks::textures_left(&[off(&bare)], &[on(&bare)]) && checks::textures_left(&[on(&bare)], &[off(&bare)]));
    for m in [&own, &shape] { assert!(!checks::textures_left(&[off(m)], &[on(m)]), "{m:?}"); }
    // a swap says what came, and a row that only got another tag didn't switch
    assert!(!checks::textures_left(&[on(&bare), off(&own)], &[off(&bare), on(&own)]));
    assert!(!checks::textures_left(&[on(&bare)], &[on(&bare)]));
    // nothing while the game is closed
    crate::launch::TEST_PROCS.with(|p| *p.borrow_mut() = Some(vec![]));
    assert_eq!(checks::left_for_the_start("nte", &[off(&bare)], &[on(&bare)]), None);
}

/// gachamod's build of the plugin goes in instead of Anomaly's own, all changes are one look then, and a switch is done when it says so. The
/// build before does the same: a game that runs while gachamod is updated has it.
#[test]
fn our_plugin_says_when_a_switch_shows() { for build in ["gachamod2", "gachamod1"] { a_switch_shows_with(build); } }
fn a_switch_shows_with(build: &str) {
    let own = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../third-party/anomaly/mod-manager-3.2.1-{build}.dll"));
    let t = Tmp::new(&format!("anomaly-{build}"));
    let (data, win) = (t.0.join("data"), t.0.join("Win64"));
    for d in ["Anomaly/config", "Anomaly/logs", "Anomaly/plugins/ModManager"] { fs::create_dir_all(win.join(d)).unwrap(); }
    fs::create_dir_all(anomaly::mods_dir(&data)).unwrap();
    // the file that is checked by its sha is the one in the repository
    fs::copy(&own, win.join("Anomaly/plugins/ModManager/plugin.dll")).unwrap();
    let skin = |n: &str, who: &str| t.set(&format!("lib/{n}"), &format!("{n}_P"), &[&format!("HT/Content/Characters/Player/{who}/skin.uasset")]);
    let (zero, red) = (skin("Zero", "051_female"), skin("Red", "004_lacrimosa"));
    let stand = std::rc::Rc::new(Stand { win: win.clone(), dir: anomaly::mods_dir(&data), scripts: "Script_P.pak", broken: "Bad_P.pak", loaded: Default::default(), failed: Default::default(), waits: Default::default(), world: Default::default(), looks: Default::default() });
    let (at, lib, log) = (Place::anomaly(&data), Library::default(), win.join("Anomaly/logs/anomaly-runtime.jsonl"));
    fs::write(&log, "{\"message\":\"refresh=Failed from an earlier switch\"}\n").unwrap();
    let looks = std::rc::Rc::new(std::cell::Cell::new(0));
    let go = |on: &[&PathBuf], says: &'static str| {
        looks.set(0);
        let lay: Lay = [&zero, &red].iter().map(|m| (m.to_path_buf(), on.contains(m))).collect();
        let (s, l, log) = (stand.clone(), looks.clone(), log.clone());
        let game = anomaly::Game::new(Box::new(move |what| {
            if what == "pak reload" {
                s.look();
                l.set(l.get() + 1);
                if !says.is_empty() { std::io::Write::write_all(&mut fs::File::options().append(true).open(&log).unwrap(), format!("{{\"message\":\"{says}\",\"fields\":{{}}}}\n").as_bytes()).unwrap(); }
            }
            Ok(s.says())
        }), Duration::ZERO, 7, win.clone(), anomaly::mods_dir(&data));
        (apply_lay(&at, &lib, &lay, Some(&game)).unwrap().live, looks.get())
    };
    assert_eq!(go(&[&zero, &red], "refresh=Updated paths=2 resident=2"), (Some(Ok(())), 1), "both characters in one look");
    assert_eq!(go(&[&red], "refresh=Partial detail=x paths=1 | one by one: <051> not-drawn"), (Some(Err(Kept::Undrawn)), 1));
    // not a word: the game may be at a loading screen, and nothing says it went wrong
    assert_eq!(go(&[&zero, &red], ""), (Some(Ok(())), 1));
}

/// Who waits for a change hears when the game has it, and what went wrong. The time it takes follows the size of what is new.
#[test]
fn a_wait_ends_when_the_game_has_the_change() {
    let game = "nte-test-turns";
    // nothing was asked for, and a game that doesn't switch while it runs
    assert_eq!(shown(game, Duration::from_secs(5)), None);
    turn(game, |t| t.asked += 1);
    let begun = Instant::now();
    assert_eq!(shown(game, Duration::from_secs(5)), None);
    assert!(begun.elapsed() < Duration::from_secs(1));
    over(game, 1, Some("no".into()));
    assert_eq!(shown(game, Duration::ZERO), Some("no".into()));
    assert!(turn(game, |t| t.since.is_none()));

    let far = |ms: u64| way_along(Duration::from_millis(ms), Duration::from_secs(4));
    assert_eq!(far(2000), 0.5);
    assert!(far(3600) >= 0.9 && far(4000) > far(3600) && far(60_000) < 1.0, "it never says done by itself");
    let (small, big) = (anomaly::takes(12.0), anomaly::takes(488.0));
    assert!(small < Duration::from_secs(2) && big > Duration::from_secs(4) && big < Duration::from_secs(7), "{small:?} {big:?}");
    // a PC that is three times as slow: the next one is nearer
    anomaly::took(488.0, Duration::from_secs(16));
    assert!(anomaly::takes(488.0) > Duration::from_secs(9));
    anomaly::took(2.0, Duration::from_secs(16));
    assert!(anomaly::takes(488.0) < Duration::from_secs(13), "a small one says nothing about the disk");
}

/// Zero (F) can't be drawn again out of her original look or back into it (the owner's runs of 2026-12-25).
#[test]
fn zero_says_when_she_waits_for_the_next_start() {
    let m = |id: &str, who: &str, enabled: bool| crate::model::ModEntry { id: id.into(), character: Some(who.into()), enabled, ..Default::default() };
    let (z, l) = ("Zero (F)", "Lacrimosa");
    let mut bare = None;
    assert_eq!(super::anomaly::redraw_of("pid=1 pak_mods.mounted id=a\n"), None);
    assert_eq!(super::anomaly::redraw_of("refresh=Unsupported detail=x\npid=1 refresh=Updated paths=2\npid=1 pak_mods.mounted id=a"), Some(true));
    assert_eq!(super::anomaly::redraw_of("refresh=Partial detail=face"), Some(true));
    assert_eq!(super::anomaly::redraw_of("refresh=Updated\nrefresh=Failed off-for-this-run"), Some(false));
    assert_eq!(super::anomaly::redraw_of("refresh=skipped off for this run of the game"), Some(false));
    assert_eq!(super::anomaly::redraw_of("refresh=Partial detail=face paths=9 | one by one: <051> not-drawn <004> packages=1"), Some(false));
    // as the core writes it, with more of its own lines after it
    let line = |m: &str| format!("{{\"timestamp\":\"2026-12-26T02:12:23Z\",\"component\":\"plugin-manager\",\"message\":\"{m}\",\"fields\":{{}}}}\n");
    assert_eq!(super::anomaly::redraw_of(&(line("refresh=Updated") + &line("no graphics callbacks"))), Some(true));
    assert_eq!(super::anomaly::redraw_of(&(line("pak_mods.mounted id=anby_P") + &line("refresh=NotResident paths=14 resident=0"))), Some(true));
    let mut stays = |before: &[crate::model::ModEntry], changed: &[crate::model::ModEntry], pid: u32| checks::zero_stays(before, changed, &mut bare, pid);
    // the game began with one of hers on: from one to another works, back to nothing doesn't
    assert!(!stays(&[m("a", z, true), m("b", z, false)], &[m("a", z, false), m("b", z, true)], 1));
    assert!(stays(&[m("a", z, false), m("b", z, true)], &[m("b", z, false)], 1));
    // it began with none: nothing of hers shows for the rest of that run
    assert!(stays(&[m("a", z, false), m("b", z, false)], &[m("a", z, true)], 2));
    assert!(stays(&[m("a", z, true), m("b", z, false)], &[m("a", z, false), m("b", z, true)], 2));
    assert!(!stays(&[m("a", z, true), m("b", z, false)], &[m("a", z, false), m("b", z, true)], 3), "the next run is another one");
    // somebody else, and a row that only got another tag
    assert!(!stays(&[m("a", z, false), m("c", l, false)], &[m("c", l, true)], 2));
    assert!(!stays(&[m("a", z, true)], &[m("a", z, true)], 2));
}

/// At install the player picks one of each, and what they don't pick stays out. The files say whose skin it is, also after the pick.
#[test]
fn an_archive_with_versions_asks_which() {
    let t = Tmp::new("ask");
    let (data, mods) = (t.0.join("data"), t.0.join("lib"));
    fs::create_dir_all(&mods).unwrap();
    let db = Db::memory().unwrap();
    crate::games::save_paths(&db, "nte", &crate::games::GamePaths { mods_dir: Some(mods.to_string_lossy().into_owned()), ..Default::default() }).unwrap();
    let db: Shared = Arc::new(Mutex::new(db));
    let meta = crate::install::InstallMeta { name: Some("Coat".into()), ..Default::default() };
    with_versions(&t, "pack");
    let stage = || crate::install::stage_any(&data, &t.0.join("pack")).unwrap();
    let s = stage();
    let asked = crate::install::place(&db, &data, "nte", &s, &meta, &[]).unwrap().needs_choice.unwrap();
    assert_eq!(asked.iter().map(|c| (c.label.as_str(), c.group)).collect::<Vec<_>>(),
        [("Coat", Some(0)), ("CoatNoMask", Some(0)), ("Sword_Big", Some(3)), ("Sword_Long", Some(3)), ("Sword_Small", Some(3)), ("Coat_Size89", None)]);
    let keys: Vec<String> = ["CoatNoMask", "Sword_Long"].iter().map(|n| asked.iter().find(|c| c.label == *n).unwrap().key.clone()).collect();
    let m = crate::install::place(&db, &data, "nte", &s, &meta, &keys).unwrap().installed.remove(0);
    assert_eq!(laid(Path::new(&m.path)), ["CoatNoMask_P", "Sword_Long_P"]);
    assert!(said(Path::new(&m.path), "nte").is_empty());

    // all of them, without asking: the others lie in the mod, off
    let m = crate::install::place_all(&db, &data, "nte", &stage(), &meta).unwrap().installed.remove(0);
    let parts: Vec<(String, bool)> = crate::library::parts_in(Path::new(&m.path)).into_iter().map(|p| (p.name, p.enabled)).collect();
    assert_eq!(parts, [("Coat", true), ("Coat_Size89", true), ("CoatNoMask", false), ("Sword_Big", true), ("Sword_Long", false), ("Sword_Small", false)].map(|(n, on)| (n.to_string(), on)));
    assert!(said(Path::new(&m.path), "nte").is_empty());
}

/// Installed before gachamod asked: the pick is kept with the mod's details, through an update of the mod too.
#[test]
fn a_pick_is_kept_with_the_mod() {
    let t = Tmp::new("pick");
    let db = library(&t);
    let whole = |stem: &str| t.whole("lib/Coat", stem, &[(BODY, &[HAT])]);
    let dir = whole("Coat_Red_P");
    whole("Coat_Blue_P");
    let id = crate::library::scan(&db, "sp").unwrap()[0].id.clone();
    assert_eq!(laid(&dir), ["Coat_Blue_P"]);
    let pick = |p: &str| crate::library::update_meta(&db.lock().unwrap(), "sp", &id, &crate::library::MetaPatch { pick: Some(p.into()), ..Default::default() });
    pick("Coat_Red_P").unwrap();
    assert_eq!(laid(&dir), ["Coat_Red_P"]);
    pick("Coat_Blue_P").unwrap();
    assert_eq!((laid(&dir), crate::library::read_sidecar(&dir).unwrap().versions), (vec!["Coat_Blue_P".to_string()], vec!["Coat_Blue_P".to_string()]));
    assert!(pick("Coat_Green_P").is_err());
}

fn library(t: &Tmp) -> crate::db::Shared {
    let game = t.0.join("Silver Palace");
    fs::create_dir_all(game.join("SilverPalace/Content/Paks")).unwrap();
    fs::write(game.join("SilverPalaceClient.exe"), b"").unwrap();
    let mods = t.0.join("lib");
    fs::create_dir_all(&mods).unwrap();
    let db = Db::memory().unwrap();
    crate::games::save_paths(&db, "sp", &crate::games::GamePaths { game_dir: Some(game.join("SilverPalace").to_string_lossy().into()), mods_dir: Some(mods.to_string_lossy().into()), ..Default::default() }).unwrap();
    // the folder inside was picked, the game's own is what counts
    assert_eq!(crate::games::paths(&db, "sp").unwrap().game_dir.as_deref(), Some(&*game.to_string_lossy()));
    Arc::new(Mutex::new(db))
}

#[test]
fn the_library_knows_these_mods() {
    let t = Tmp::new("library");
    let db = library(&t);
    t.set("lib/Munin/Bunny", "Bunny_P", &[BODY]);
    t.set("lib/Munin/DISABLED Vertin", "Vertin_P", &[BODY, HAT]);
    t.set("lib/Munin/DISABLED Hat", "Hat_P", &[HAT]);
    t.set("lib/Hide UID", "Uid_P", &[UID]);
    let mods = crate::library::scan(&db, "sp").unwrap();
    let named = |n: &str| mods.iter().find(|m| m.name == n).unwrap_or_else(|| panic!("{n} in {:?}", mods.iter().map(|m| &m.name).collect::<Vec<_>>())).id.clone();
    assert_eq!(mods.len(), 4);
    assert_eq!(mods.iter().filter(|m| m.enabled).count(), 2);
    let on = |db: &crate::db::Shared| { let d = db.lock().unwrap(); let mut v: Vec<String> = crate::library::list(&d, "sp").unwrap().into_iter().filter(|m| m.enabled).map(|m| m.name).collect(); v.sort(); v };

    // one that changes the same file turns the other off, one that changes another file doesn't
    assert!(mods.iter().filter(|m| m.name != "Hide UID").all(|m| m.character.as_deref() == Some("Munin")));
    crate::library::set_enabled(&db.lock().unwrap(), "sp", &[named("Hat")], true).unwrap();
    assert_eq!(on(&db), ["Bunny", "Hat", "Hide UID"]);
    crate::library::set_enabled(&db.lock().unwrap(), "sp", &[named("Vertin")], true).unwrap();
    assert_eq!(on(&db), ["Hide UID", "Vertin"]);

    let there = || { let mut v: Vec<String> = fs::read_dir(target(&t.0.join("Silver Palace/SilverPalace"))).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".utoc")).collect(); v.sort(); v };
    sync(&db, "sp", true).unwrap();
    assert_eq!(there(), ["Uid_P.utoc", "Vertin_P.utoc"]);
    // a start without mods, and the next one with them
    sync(&db, "sp", false).unwrap();
    assert!(there().is_empty());
    sync(&db, "sp", true).unwrap();
    assert_eq!(there().len(), 2);
}

/// Several at once ("Turn all on"): of two sets with one file only the newest goes on, whichever is named first.
#[test]
fn two_sets_of_one_file_never_go_on_together() {
    for game in ["sp", "nte"] {
        let t = Tmp::new(&format!("together-{game}"));
        let (db, who) = if game == "sp" { (library(&t), "Munin/") } else { (everness(&t, "Client/WindowsNoEditor/HT").2, "") };
        let (body, hat) = if game == "sp" { (BODY, HAT) } else { (COAT, "HT/Content/UI/UMG_Uid.uasset") };
        for (dir, stem, files) in [("Old", "Old_P", vec![body]), ("New", "New_P", vec![body, hat]), ("Hat", "Hat_P", vec![hat]), ("Other", "Other_P", vec![UID])] { t.set(&format!("lib/{who}DISABLED {dir}"), stem, &files); }
        let mods = crate::library::scan(&db, game).unwrap();
        let id = |n: &str| mods.iter().find(|m| m.name == n).unwrap().id.clone();
        let d = db.lock().unwrap();
        for m in &mods { crate::library::put_row(&d, &crate::model::ModEntry { installed_at: match m.name.as_str() { "New" => 300, "Hat" => 200, _ => 100 }, ..m.clone() }).unwrap(); }
        // the ones that can be on together, the first named wins
        assert_eq!(crate::library::together(&d, game, &[id("Hat"), id("New"), id("Old"), id("Other")]).unwrap(), (vec![id("Hat"), id("Old"), id("Other")], vec![(id("New"), id("Hat"))]));
        for asked in [["Old", "New", "Hat", "Other"], ["Hat", "Other", "New", "Old"]] {
            let c = crate::library::set_enabled(&d, game, &asked.map(id), true).unwrap();
            let mut on: Vec<String> = crate::library::list(&d, game).unwrap().into_iter().filter(|m| m.enabled).map(|m| m.name).collect();
            on.sort();
            assert_eq!(on, ["New", "Other"], "{game}");
            assert!(c.notes.iter().any(|n| n == "Old stays off. New changes the same files, and the game can only load one of them"), "{:?}", c.notes);
            crate::library::set_enabled(&d, game, &["New", "Other"].map(id), false).unwrap();
        }
        // and a row can say which one it is off for
        crate::library::set_enabled(&d, game, &[id("New")], true).unwrap();
        if game == "sp" { assert_eq!(crate::library::off_for(&d, game, &[id("Old"), id("Other"), id("New")]).unwrap(), std::collections::HashMap::from([(id("Old"), id("New"))])); }
    }
}

#[test]
fn every_copy_of_the_game_is_found() {
    let t = Tmp::new("copies");
    let g = crate::games::def("sp").unwrap();
    // the folder a launcher or Windows names, and the game's folder in it
    for (named, game, exe) in [
        ("Global", "Global/Silver Palace", "SilverPalaceClient.exe"),
        ("CN/Silver Palace/SilverPalace", "CN/Silver Palace", "SilverPalaceClient.exe"),
        ("Bili", "Bili/Silver Palace BiliBili", "SilverPalaceClient.exe"),
        // Epic's copy, without the starter
        ("Epic Games/SilverPalaceLauncherEpic", "Epic Games/SilverPalaceLauncherEpic/epic/Game/Silver Palace Epic", "SilverPalace/Binaries/Win64/SilverPalaceClient-Win64-Shipping.exe"),
    ] {
        t.file(&format!("{game}/{exe}"), b"");
        fs::create_dir_all(t.0.join(named)).unwrap();
        let found = crate::games::find_game_dir_deep(g, &t.0.join(named)).unwrap_or_else(|| panic!("{named}"));
        assert_eq!(fs::canonicalize(found).unwrap(), fs::canonicalize(t.0.join(game)).unwrap(), "{named}");
    }
}

// ── Silverium ──

/// A game that switches mods while it runs: what is loaded, and every order it got with whether the file was there.
#[derive(Default)]
struct Running { loaded: std::cell::RefCell<Vec<String>>, orders: std::cell::RefCell<Vec<String>>, stuck: bool }
impl Running {
    fn key(p: &Path) -> String { p.to_string_lossy().replace('\\', "/").to_lowercase() }
    fn note(&self, what: &str, p: &Path) { self.orders.borrow_mut().push(format!("{what} {}{}", p.file_name().unwrap().to_string_lossy(), if p.is_file() { "" } else { " (gone)" })); }
    fn took(&self) -> Vec<String> { std::mem::take(&mut self.orders.borrow_mut()) }
}
impl Swap for Running {
    fn mounted(&self) -> std::result::Result<Vec<String>, Kept> { Ok(self.loaded.borrow().clone()) }
    fn add(&self, p: &Path) -> std::result::Result<(), Kept> { self.note("add", p); if self.stuck { return Err("busy".into()); } self.loaded.borrow_mut().push(Self::key(p)); Ok(()) }
    fn drop(&self, p: &Path) -> std::result::Result<(), Kept> { self.note("drop", p); self.loaded.borrow_mut().retain(|x| *x != Self::key(p)); Ok(()) }
    fn show(&self) -> std::result::Result<(), Kept> { self.orders.borrow_mut().push("show".into()); Ok(()) }
}

#[test]
fn mods_switch_while_the_game_runs() {
    let d = tempfile::tempdir().unwrap();
    let game = d.path().join("SilverPalace");
    std::fs::create_dir_all(silverium::beside_exe(&game)).unwrap();
    let set = |name: &str| { let m = d.path().join(name); std::fs::create_dir_all(&m).unwrap(); for e in ["pak", "utoc", "ucas"] { std::fs::write(m.join(format!("{name}_P.{e}")), format!("{name}{e}")).unwrap(); } m };
    let (red, blue) = (set("Red"), set("Blue"));
    let (at, run) = (Place::silverium(&game), Running::default());
    let ok = |s: Synced| assert_eq!(s.live, Some(Ok(())));

    // before the start: files only, and no plugin file, which is for the other way
    assert_eq!(apply_in(&at, &Library::default(), &[red.clone()], None).unwrap(), Synced { added: 3, ..Default::default() });
    assert!(!at.home.join("SpLocalContent.uplugin").exists());
    run.loaded.borrow_mut().push(Running::key(&at.dir.join("Red_P.pak")));

    ok(apply_in(&at, &Library::default(), &[blue.clone()], Some(&run)).unwrap());
    assert_eq!(run.took(), ["drop Red_P.pak", "add Blue_P.pak", "show"], "dropped while its files are there, drawn once");
    assert!(at.dir.join("Blue_P.ucas").is_file() && !at.dir.join("Red_P.utoc").exists());
    ok(apply_in(&at, &Library::default(), &[blue.clone()], Some(&run)).unwrap());
    assert!(run.took().is_empty(), "nothing changed");

    // the mod got a new file: the game lets go of the old one first
    std::fs::write(blue.join("Blue_P.ucas"), "another picture").unwrap();
    ok(apply_in(&at, &Library::default(), &[blue.clone()], Some(&run)).unwrap());
    assert_eq!(run.took(), ["drop Blue_P.pak", "add Blue_P.pak", "show"]);

    // files that were there already without being loaded (the game held them when the mod went off) are loaded again
    run.loaded.borrow_mut().clear();
    ok(apply_in(&at, &Library::default(), &[blue.clone()], Some(&run)).unwrap());
    assert_eq!(run.took(), ["add Blue_P.pak", "show"]);

    ok(apply_in(&at, &Library::default(), &[], Some(&run)).unwrap());
    assert_eq!(run.took(), ["drop Blue_P.pak", "show"]);
    assert!(!at.dir.join("Blue_P.pak").exists());

    let stuck = Running { stuck: true, ..Default::default() };
    let s = apply_in(&at, &Library::default(), &[red], Some(&stuck)).unwrap();
    assert_eq!((s.added, s.live), (3, Some(Err("busy".into()))), "the files are there for the next start all the same");
}

/// Silverium's own app is there with the same winmm.dll and a runtime of another version: that one is never written over, and what
/// it writes stays with it.
#[test]
fn another_runtime_of_silveriums_stays() {
    let d = tempfile::tempdir().unwrap();
    let game = d.path().join("SilverPalace");
    let (win, mods) = (silverium::beside_exe(&game), silverium::mods_dir(&game));
    std::fs::create_dir_all(&mods).unwrap();
    for f in ["SilveriumRuntime.asi", "SilveriumRuntime.json", "SilveriumRuntime.log"] { std::fs::write(win.join(f), "theirs").unwrap(); }
    assert_eq!(silverium::other(&game).as_deref(), Some("SilveriumRuntime.asi"));
    assert!(silverium::place(&d.path().join("data"), &game).unwrap_err().to_string().contains("(SilveriumRuntime.asi)"));
    // gachamod had only put winmm.dll there
    std::fs::write(mods.join("gachamod-silverium.json"), r#"{"files":["winmm.dll"]}"#).unwrap();
    assert_eq!(silverium::take_out(&game), 0);
    for f in ["SilveriumRuntime.asi", "SilveriumRuntime.json", "SilveriumRuntime.log"] { assert_eq!(std::fs::read_to_string(win.join(f)).unwrap(), "theirs"); }
    assert!(!mods.exists());
}

/// The two real files, from the address in silverium.rs (9 MB): in and out of a made-up game folder.
#[tokio::test]
#[ignore]
async fn silveriums_files_go_in_and_out() {
    let d = tempfile::tempdir().unwrap();
    let (data, game) = (d.path().join("data"), d.path().join("SilverPalace"));
    let win = silverium::beside_exe(&game);
    std::fs::create_dir_all(&win).unwrap();
    assert!(!silverium::here(&data) && silverium::place(&data, &game).is_err());
    silverium::get(&crate::http_client().unwrap(), &data, |_, _| {}).await.unwrap();
    assert!(silverium::here(&data));
    silverium::place(&data, &game).unwrap();
    silverium::place(&data, &game).unwrap();
    assert!(win.join("winmm.dll").is_file() && win.join("SilveriumRuntime.asi").is_file() && silverium::other(&game).is_none());
    // gachamod's build of the runtime, also where the original went in before there was one
    let own = std::fs::read(data.join("silverium/SilveriumRuntime-2.1.0-gachamod2.asi")).unwrap();
    assert!(std::fs::read(win.join("SilveriumRuntime.asi")).unwrap() == own && silverium::whole(&game));
    std::fs::copy(data.join("silverium/SilveriumRuntime.asi"), win.join("SilveriumRuntime.asi")).unwrap();
    assert!(silverium::whole(&game));
    silverium::place(&data, &game).unwrap();
    assert!(std::fs::read(win.join("SilveriumRuntime.asi")).unwrap() == own);
    // and gachamod's build before this one, which stays where the new one can't be loaded
    let before = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../third-party/silverium/SilveriumRuntime-2.1.0-gachamod1.asi")).unwrap();
    std::fs::write(win.join("SilveriumRuntime.asi"), &before).unwrap();
    std::fs::remove_file(data.join("silverium/SilveriumRuntime-2.1.0-gachamod2.asi")).unwrap();
    assert!(silverium::whole(&game));
    silverium::place(&data, &game).unwrap();
    assert!(std::fs::read(win.join("SilveriumRuntime.asi")).unwrap() == before);
    std::fs::write(data.join("silverium/SilveriumRuntime-2.1.0-gachamod1.asi"), &before).unwrap();
    silverium::get(&crate::http_client().unwrap(), &data, |_, _| {}).await.unwrap();
    assert!(!data.join("silverium/SilveriumRuntime-2.1.0-gachamod1.asi").exists());
    silverium::place(&data, &game).unwrap();
    assert!(std::fs::read(win.join("SilveriumRuntime.asi")).unwrap() == own && silverium::whole(&game));
    // without its settings the runtime crashes the game
    let set: serde_json::Value = serde_json::from_slice(&std::fs::read(win.join("SilveriumPatterns.json")).unwrap()).unwrap();
    assert!(set["schemaVersion"] == 3 && set["targets"].as_array().unwrap().len() == 2);
    // the launcher cleaned up
    std::fs::remove_file(win.join("SilveriumPatterns.json")).unwrap();
    std::fs::remove_file(win.join("winmm.dll")).unwrap();
    assert!(!silverium::whole(&game));
    silverium::place(&data, &game).unwrap();
    assert!(silverium::whole(&game));
    assert!(win.join("winmm.dll").is_file() && win.join("SilveriumPatterns.json").is_file());
    assert_eq!(silverium::take_out(&game), 0);
    assert_eq!(std::fs::read_dir(&win).unwrap().count(), 0, "nothing of it is left");
    // Silverium's own app put them there: they aren't gachamod's to take
    for f in ["winmm.dll", "SilveriumRuntime.asi"] { std::fs::copy(data.join("silverium").join(f), win.join(f)).unwrap(); }
    std::fs::write(win.join("SilveriumPatterns.json"), "{}").unwrap();
    silverium::place(&data, &game).unwrap();
    assert!(std::fs::read(win.join("SilveriumRuntime.asi")).unwrap() == std::fs::read(data.join("silverium/SilveriumRuntime.asi")).unwrap(), "theirs isn't changed for gachamod's");
    silverium::take_out(&game);
    assert_eq!(std::fs::read_dir(&win).unwrap().count(), 3);
    std::fs::write(win.join("winmm.dll"), "somebody else's").unwrap();
    assert_eq!(silverium::other(&game).as_deref(), Some("winmm.dll"));
    assert!(silverium::place(&data, &game).is_err() && std::fs::read(win.join("winmm.dll")).unwrap() == b"somebody else's");
    // the same winmm.dll, and a newer runtime from its own app
    std::fs::copy(data.join("silverium").join("winmm.dll"), win.join("winmm.dll")).unwrap();
    std::fs::write(win.join("SilveriumRuntime.asi"), "a newer one").unwrap();
    assert!(silverium::place(&data, &game).is_err() && std::fs::read(win.join("SilveriumRuntime.asi")).unwrap() == b"a newer one");
}

/// gachamod's side of the pipe against the real runtime, for a new version of it. SILVERIUM_HOST: work/build/silver-palace/
/// silverium-host.rs, compiled under a name with "silverpalaceclient-win64-shipping" in it, in a folder with the runtime and a
/// SilveriumPatterns.json, the one `place` writes. Without that file the host has to crash like the game did. Not while the game runs.
#[test]
#[ignore]
fn the_real_runtime_answers() {
    let Some(host) = std::env::var_os("SILVERIUM_HOST").map(PathBuf::from) else { return };
    let asi = host.with_file_name("SilveriumRuntime.asi");
    let mut run = std::process::Command::new(&host).arg(&asi).spawn().unwrap();
    std::thread::sleep(std::time::Duration::from_secs(2));
    let game = silverium::Game { version: String::new() };
    let (listed, added, shown, ready) = (game.mounted(), game.add(Path::new(r"C:\x\none_P.pak")), game.show(), silverium::connect(&[run.id()], Duration::ZERO).is_ok());
    let _ = run.kill();
    let _ = run.wait();
    assert_eq!((listed, shown), (Ok(vec![]), Ok(())));
    assert_eq!(added, Err("Pak file does not exist on disk".into()));
    assert!(!ready, "it has no Unreal in it, so it can't switch anything");
    assert!(game.mounted().is_err(), "nobody there any more");
}

#[test]
fn how_a_start_with_silverium_went() {
    let run = |steps: &[(bool, bool)]| { let at = std::cell::Cell::new(0); watch(std::time::Duration::from_millis(60), std::time::Duration::from_millis(5), &|| { let n = at.get(); at.set(n + 1); steps[n.min(steps.len() - 1)] }) };
    assert_eq!(run(&[(false, false), (false, false), (true, false), (true, true)]), CameUp::Yes);
    assert_eq!(run(&[(false, false), (true, false)]), CameUp::Without);
    assert_eq!(run(&[(false, false), (true, false), (false, false)]), CameUp::Closed);
    assert_eq!(run(&[(false, false)]), CameUp::NoGame);
}

// ── Neverness to Everness: the folder the player's mod loader reads ──

const COAT: &str = "HT/Content/Characters/Player/025_hathor_1/Blueprints/Hathor_Actor.uasset";
const HUD: &str = "HT/Content/UI/Hud/W_Uid.uasset";

/// The game with its library: (game folder, project folder, database).
fn everness(t: &Tmp, project: &str) -> (PathBuf, PathBuf, crate::db::Shared) { everness_in(t, project, Db::memory().unwrap()) }
fn everness_in(t: &Tmp, project: &str, db: Db) -> (PathBuf, PathBuf, crate::db::Shared) {
    let game = t.0.join("Neverness To Everness");
    let ht = game.join(project);
    fs::create_dir_all(ht.join("Content/Paks")).unwrap();
    fs::create_dir_all(ht.join("Binaries/Win64")).unwrap();
    fs::write(ht.join("Binaries/Win64/HTGame.exe"), b"").unwrap();
    fs::write(game.join("NTEGlobalLauncher.exe"), b"").unwrap();
    let mods = t.0.join("lib");
    fs::create_dir_all(&mods).unwrap();
    // the folder with the game's own exe is a likely pick too
    crate::games::save_paths(&db, "nte", &crate::games::GamePaths { game_dir: Some(ht.join("Binaries/Win64/HTGame.exe").to_string_lossy().into()), mods_dir: Some(mods.to_string_lossy().into()), ..Default::default() }).unwrap();
    assert_eq!(crate::games::paths(&db, "nte").unwrap().game_dir.map(PathBuf::from), Some(game.clone()));
    assert_eq!(crate::launch::config(&db, "nte").unwrap().custom_exe, None, "the game's own exe isn't a different one");
    (game, ht, Arc::new(Mutex::new(db)))
}

fn listed(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = walkdir::WalkDir::new(dir).into_iter().flatten().filter(|e| e.file_type().is_file()).map(|e| rel_name(dir, e.path())).collect();
    v.sort();
    v
}

#[test]
fn everness_gets_a_signature_for_every_mod() {
    let t = Tmp::new("nte-sig");
    let (_, ht, db) = everness(&t, "Client/WindowsNoEditor/HT");
    // the game's own: kind, version, the studio's 512 bytes, one checksum
    let head = [&0x7383_2DAA_u32.to_le_bytes()[..], &1u32.to_le_bytes(), &512u32.to_le_bytes(), &[7u8; 512]].concat();
    fs::write(ht.join("Content/Paks/pakchunk0-Windows.sig"), [&head[..], &1u32.to_le_bytes(), &9u32.to_le_bytes()].concat()).unwrap();
    t.set("lib/Coat", "Coat_P", &[COAT]);
    // one that brings somebody else's, and a name the game would pass over
    t.set("lib/Hud", "Hud", &[HUD]);
    fs::write(t.0.join("lib/Hud/Hud.sig"), b"a copy").unwrap();
    let big = vec![5u8; 150_000];
    fs::write(t.0.join("lib/Hud/Hud.pak"), &big).unwrap();
    crate::library::scan(&db, "nte").unwrap();
    sync(&db, "nte", true).unwrap();
    let tilde = ht.join("Content/Paks/~mods");
    assert_eq!(listed(&tilde), ["Coat_P.pak", "Coat_P.sig", "Coat_P.ucas", "Coat_P.utoc", "Hud_P.pak", "Hud_P.sig", "Hud_P.ucas", "Hud_P.utoc", "gachamod.json"]);
    let sums = |pak: &[u8]| pak.chunks(65536).flat_map(|c| crc32fast::hash(c).to_le_bytes()).collect::<Vec<u8>>();
    for name in ["Coat_P", "Hud_P"] {
        let pak = fs::read(tilde.join(format!("{name}.pak"))).unwrap();
        let blocks = pak.len().div_ceil(65536) as u32;
        assert_eq!(fs::read(tilde.join(format!("{name}.sig"))).unwrap(), [&head[..], &blocks.to_le_bytes(), &sums(&pak)].concat(), "{name}");
    }
    // nothing to do the second time, and a new version of the mod gets a new one
    assert_eq!(sync(&db, "nte", true).unwrap(), Synced::default());
    fs::remove_file(t.0.join("lib/Hud/Hud.pak")).unwrap();
    fs::write(t.0.join("lib/Hud/Hud.pak"), vec![6u8; 150_000]).unwrap();
    fs::File::options().write(true).open(t.0.join("lib/Hud/Hud.pak")).unwrap().set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(5)).unwrap();
    sync(&db, "nte", true).unwrap();
    assert!(fs::read(tilde.join("Hud_P.sig")).unwrap().ends_with(&sums(&vec![6u8; 150_000])));
    sync(&db, "nte", false).unwrap();
    assert!(!tilde.exists());
}

#[test]
fn a_disconnected_game_is_left_alone_until_the_player_connects_it() {
    let t = Tmp::new("nte-leave");
    let (game, ht, db) = everness(&t, "Client/WindowsNoEditor/HT");
    t.set("lib/Coat", "Coat_P", &[COAT]);
    crate::library::scan(&db, "nte").unwrap();
    sync(&db, "nte", true).unwrap();
    let tilde = ht.join("Content/Paks/~mods");
    assert!(tilde.join("Coat_P.pak").is_file());
    db.lock().unwrap().set_setting("nte.closeOnLaunch", "1").unwrap();

    crate::reset::disconnect(&db, "nte").unwrap();
    assert!(!tilde.exists(), "nothing of gachamod's is left in the game");
    let d = db.lock().unwrap();
    let now = crate::games::paths(&d, "nte").unwrap();
    assert!(now.game_dir.is_none() && now.mods_dir.is_some());
    assert_eq!(crate::library::list(&d, "nte").unwrap().len(), 1, "the mods stay");
    assert_eq!(d.setting("nte.closeOnLaunch").unwrap(), None);
    // the search finds it and leaves it
    let found = [crate::games::Found { game: "nte", game_dir: Some(game.clone()), ..Default::default() }];
    crate::games::apply(&d, &found).unwrap();
    assert!(crate::games::paths(&d, "nte").unwrap().game_dir.is_none());
    // Connect in Settings
    d.set_setting("nte.disconnected", "0").unwrap();
    crate::games::apply(&d, &found).unwrap();
    assert_eq!(crate::games::paths(&d, "nte").unwrap().game_dir.map(PathBuf::from), Some(game));
    drop(d);
    assert!(crate::reset::disconnect(&db, "gi").is_err(), "XXMI's loaders have a button of their own");
    sync(&db, "nte", true).unwrap();
    assert!(tilde.join("Coat_P.pak").is_file());
}

#[test]
fn everness_mods_go_where_the_loader_looks() {
    let t = Tmp::new("nte");
    let (_, ht, db) = everness(&t, "Client/WindowsNoEditor/HT");
    t.set("lib/Coat", "Coat_P", &[COAT]);
    t.set("lib/DISABLED Hud", "Hud_P", &[HUD]);
    let mods = crate::library::scan(&db, "nte").unwrap();
    assert_eq!(mods.iter().find(|m| m.name == "Coat").unwrap().character.as_deref(), Some("Hathor"), "a folder on the way says who it is");
    assert_eq!(mods.iter().find(|m| m.name == "Hud").unwrap().character, None);

    let (tilde, aurora) = (ht.join("Content/Paks/~mods"), ht.join("Content/Paks/AuroraMods"));
    let seen = || crate::games::list(&db.lock().unwrap()).unwrap().into_iter().find(|g| g.id == "nte").unwrap().loader_seen;
    assert_eq!(seen(), None);
    assert_eq!(sync(&db, "nte", true).unwrap().added, 3);
    assert_eq!(listed(&tilde), ["Coat_P.pak", "Coat_P.ucas", "Coat_P.utoc", "gachamod.json"]);
    assert!(!ht.join("Mods").exists(), "Silver Palace's plugin isn't made here");

    // Aurora Launcher has its own folder: they move there, and never lie in both
    fs::create_dir_all(&aurora).unwrap();
    assert_eq!(seen().as_deref(), Some("Aurora Launcher"));
    sync(&db, "nte", true).unwrap();
    assert!(listed(&tilde).is_empty());
    assert_eq!(listed(&aurora), ["Coat_P.pak", "Coat_P.ucas", "Coat_P.utoc", "gachamod.json"]);

    // a loader in the game itself reads ~mods, whatever Aurora left behind
    fs::write(ht.join("Binaries/Win64/AyakaNTEBypasser.asi"), b"").unwrap();
    assert_eq!(seen().as_deref(), Some("AyakaNTEBypasser"));
    sync(&db, "nte", true).unwrap();
    assert!(listed(&aurora).is_empty() && listed(&tilde).len() == 4);

    // gachamod's own loader is wanted: it counts as there, also when its files are out
    fs::remove_file(ht.join("Binaries/Win64/AyakaNTEBypasser.asi")).unwrap();
    db.lock().unwrap().set_setting(sigcheck::SETTING, "1").unwrap();
    assert_eq!(seen().as_deref(), Some("UniversalSigBypasser"));
    assert!(before_start(&db, "nte", true).is_err(), "its files aren't on this PC");
    before_start(&db, "nte", false).unwrap();
    db.lock().unwrap().set_setting(sigcheck::SETTING, "0").unwrap();
    fs::remove_dir_all(&aurora).unwrap();

    // without mods, and nothing of gachamod's is left
    sync(&db, "nte", false).unwrap();
    assert!(!tilde.exists());
}

/// The loader's real files (1.2 MB from their authors' pages), and with NTE_MODS a folder of real mods' archives: they go in with
/// the mods, and out again with them.
#[tokio::test]
#[ignore]
async fn everness_gets_its_loader_with_the_mods() {
    let t = Tmp::new("nte-loader");
    let (_, ht, db) = everness(&t, "Client/WindowsNoEditor/HT");
    t.set("lib/Coat", "Coat_P", &[COAT]);
    let data = crate::pack::data_dir_of(&db.lock().unwrap());
    if let Some(d) = std::env::var_os("NTE_MODS").map(PathBuf::from) {
        for z in fs::read_dir(d).unwrap().flatten().map(|e| e.path()).filter(|p| ext(&p.to_string_lossy()) == "zip") {
            let o = crate::install::install_local(&db, &data, "nte", &[z.clone()], &[]).unwrap();
            println!("{}: {} {:?}", z.display(), o.installed.len(), o.notes);
        }
    }
    let all: Vec<String> = crate::library::scan(&db, "nte").unwrap().into_iter().map(|m| m.id).collect();
    crate::library::set_enabled(&db.lock().unwrap(), "nte", &all, true).unwrap();
    let mods = crate::library::scan(&db, "nte").unwrap();
    for m in &mods { println!("{} on={} who={:?} {:?}", m.name, m.enabled, m.character, m.version); }
    let win = ht.join("Binaries/Win64");
    let loader_files = || ["version.dll", "UniversalSigBypasser.asi"].iter().filter(|f| win.join(f).is_file()).count();
    sigcheck::get(&crate::http_client().unwrap(), &data, |_, _| {}).await.unwrap();
    set_loader(&db, "nte", true).unwrap();
    assert_eq!(loader_files(), 2);
    println!("{:?}", listed(&ht.join("Content/Paks/~mods")));
    let g = crate::games::list(&db.lock().unwrap()).unwrap().into_iter().find(|g| g.id == "nte").unwrap();
    assert!(g.loader_own && g.loader_seen.as_deref() == Some("UniversalSigBypasser"));

    // a start without mods, then one with them
    before_start(&db, "nte", false).unwrap();
    sync(&db, "nte", false).unwrap();
    assert!(loader_files() == 0 && !ht.join("Content/Paks/~mods").exists());
    before_start(&db, "nte", true).unwrap();
    sync(&db, "nte", true).unwrap();
    assert_eq!(loader_files(), 2);

    // the last mod goes off
    let on: Vec<String> = mods.iter().filter(|m| m.enabled).map(|m| m.id.clone()).collect();
    crate::library::set_enabled(&db.lock().unwrap(), "nte", &on, false).unwrap();
    sync(&db, "nte", true).unwrap();
    assert_eq!(loader_files(), 0);

    // turned off in Settings
    set_loader(&db, "nte", false).unwrap();
    assert_eq!(crate::games::list(&db.lock().unwrap()).unwrap().into_iter().find(|g| g.id == "nte").unwrap().loader_seen, None);
}

#[test]
fn everness_plays_the_copy_that_was_updated_last() {
    let t = Tmp::new("nte-quality");
    let (game, ht, db) = everness(&t, "Client/WindowsNoEditor/HT");
    let hd = game.join("hd/Client/WindowsNoEditor/HT");
    fs::create_dir_all(hd.join("Binaries/Win64")).unwrap();
    fs::write(hd.join("Binaries/Win64/HTGame.exe"), b"").unwrap();
    let g = crate::games::def("nte").unwrap();
    let time = |d: &Path, s: u64| fs::File::options().write(true).open(d.join("Binaries/Win64/HTGame.exe")).unwrap().set_modified(UNIX_EPOCH + Duration::from_secs(s)).unwrap();
    time(&ht, 2_000_000_000);
    time(&hd, 1_900_000_000);
    assert_eq!(g.project_in(&game), Some(ht.clone()));
    time(&hd, 2_100_000_000);
    assert_eq!(g.project_in(&game), Some(hd.clone()));
    t.set("lib/Coat", "Coat_P", &[COAT]);
    crate::library::scan(&db, "nte").unwrap();
    sync(&db, "nte", true).unwrap();
    assert!(hd.join("Content/Paks/~mods/Coat_P.pak").is_file() && !ht.join("Content/Paks/~mods").exists());
}

#[test]
fn everness_archives_come_into_shape() {
    let t = Tmp::new("nte-tidy");
    // packed with the game's folders, a folder of the mod's own below them
    t.set("a/Client/WindowsNoEditor/HT/Content/Paks/~mods/Bunny", "Bunny_P", &[COAT]);
    // only the loader's folder
    t.set("b/~mods", "Coat_P", &[COAT]);
    t.file("b/mod.json", b"{\"name\": \"Coat\", \"version\": \"1.4\", \"tags\": []}");
    tidy(&t.0.join("a"));
    assert_eq!(listed(&t.0.join("a")), ["Bunny/Bunny_P.pak", "Bunny/Bunny_P.ucas", "Bunny/Bunny_P.utoc"]);
    assert_eq!(tidy(&t.0.join("b")), About { name: Some("Coat".into()), version: Some("1.4".into()) }, "NTEMM's file");
    assert_eq!(listed(&t.0.join("b")), ["Coat_P.pak", "Coat_P.ucas", "Coat_P.utoc", "mod.json"]);
}

#[test]
fn the_newest_pak_version_is_read() {
    let t = Tmp::new("pak12");
    let mut b = empty_pak();
    let at = b.len() - PAK_END as usize + 21;
    b[at..at + 4].copy_from_slice(&12u32.to_le_bytes());
    assert_eq!(read_pak(&t.file("a.pak", &b)), Some(Contents::default()));
}

// ── Anomaly ──

/// Anomaly in a running game, as far as its manual and its 3.2.1 say it behaves: it looks at its settings and at the folder they name on
/// "pak reload", takes everything in there that isn't off, and takes nothing new at all while one new set changes the game's own scripts.
struct Stand { win: PathBuf, dir: PathBuf, scripts: &'static str, broken: &'static str, loaded: std::cell::RefCell<BTreeSet<String>>, failed: std::cell::Cell<bool>, waits: std::cell::Cell<bool>, world: std::cell::Cell<bool>, looks: std::cell::Cell<u32> }
impl Stand {
    fn settings(&self) -> serde_json::Value { serde_json::from_slice(&fs::read(self.win.join("Anomaly/config/pak-mods.json")).unwrap()).unwrap() }
    fn look(&self) {
        self.looks.set(self.looks.get() + 1);
        let set = self.settings();
        assert!(set["enabled"] == true && set["mode"] == "hot" && set["schemaVersion"] == 1);
        let dir = set["modsDirectory"].as_str().unwrap();
        let key = dir.replace('\\', "/").to_ascii_lowercase();
        let on = |n: &str| set["modStatesByDirectory"][&key][n.to_ascii_lowercase()] != false;
        let want: BTreeSet<String> = fs::read_dir(dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".pak") && on(n)).collect();
        if self.world.get() { self.waits.set(want != *self.loaded.borrow()); return; }
        self.waits.set(want.contains(self.scripts) && !self.loaded.borrow().contains(self.scripts));
        if self.waits.get() { return; }
        self.failed.set(want.contains(self.broken));
        *self.loaded.borrow_mut() = want.into_iter().filter(|n| n != self.broken).collect();
    }
    fn says(&self) -> serde_json::Value {
        let one = |n: &String, state: &str| serde_json::json!({ "id": n.trim_end_matches(".pak"), "file": self.dir.join(n).to_string_lossy(), "state": state, "nativeFault": state == "failed" });
        let mut mods: Vec<_> = self.loaded.borrow().iter().map(|n| one(n, "mounted")).collect();
        let mut v = serde_json::json!({ "mode": "hot", "available": true, "fullFidelity": self.world.get(), "worldReloadPending": self.waits.get() });
        if self.failed.get() { mods.push(one(&self.broken.to_string(), "failed")); v["lastError"] = "it failed".into(); }
        v["mods"] = mods.into();
        v
    }
}
fn playing(stand: &std::rc::Rc<Stand>, pid: u32, data: &Path) -> anomaly::Game {
    let s = stand.clone();
    anomaly::Game::new(Box::new(move |what| { match what { "pak reload" => s.look(), "pak status" => {} other => panic!("{other}") } Ok(s.says()) }), Duration::ZERO, pid, stand.win.clone(), anomaly::mods_dir(data))
}

#[test]
fn anomaly_switches_what_it_can_and_names_the_rest() {
    let t = Tmp::new("anomaly");
    let (data, win) = (t.0.join("data"), t.0.join("Win64"));
    fs::create_dir_all(win.join("Anomaly/config")).unwrap();
    fs::create_dir_all(anomaly::mods_dir(&data)).unwrap();
    let set = |n: &str| t.set(&format!("lib/{n}"), &format!("{n}_P"), &[COAT]);
    let (red, blue, script, bad) = (set("Red"), set("Blue"), set("Script"), set("Bad"));
    let stand = std::rc::Rc::new(Stand { win, dir: anomaly::mods_dir(&data), scripts: "Script_P.pak", broken: "Bad_P.pak", loaded: Default::default(), failed: Default::default(), waits: Default::default(), world: Default::default(), looks: Default::default() });
    let (at, lib) = (Place::anomaly(&data), Library::default());
    // each change finds the program in the game anew, as `Job::run` does
    let go = |mods: &[&PathBuf]| apply_in(&at, &lib, &mods.iter().map(|m| m.to_path_buf()).collect::<Vec<_>>(), Some(&playing(&stand, 7, &data))).unwrap();
    let loaded = || stand.loaded.borrow().iter().cloned().collect::<Vec<_>>();

    assert_eq!(go(&[&red]).live, Some(Ok(())));
    assert_eq!(loaded(), ["Red_P.pak"]);
    assert_eq!(listed(&at.dir), ["Red_P.pak", "Red_P.ucas", "Red_P.utoc", "gachamod.json"], "no signature files: the game itself never looks here");
    let s = go(&[&blue]);
    assert_eq!((s.live, s.busy, loaded()), (Some(Ok(())), 0, vec!["Blue_P.pak".to_string()]), "one out and one in");

    // one that needs a new start holds up nobody, and is said once
    assert_eq!(go(&[&blue, &red, &script]).live, Some(Err(Kept::AtStart(vec!["Script_P".into()]))));
    assert_eq!(loaded(), ["Blue_P.pak", "Red_P.pak"]);
    assert_eq!(go(&[&blue, &script]).live, Some(Ok(())));
    assert_eq!(loaded(), ["Blue_P.pak"]);
    // the same for one it can't load at all
    assert_eq!(go(&[&blue, &script, &bad]).live, Some(Err(Kept::AtStart(vec!["Bad_P".into()]))));
    assert_eq!(go(&[&red, &blue, &script, &bad]).live, Some(Ok(())));
    assert_eq!(loaded(), ["Blue_P.pak", "Red_P.pak"]);
    // another file of that name gets its chance
    fs::write(script.join("Script_P.ucas"), "a newer version of it").unwrap();
    fs::write(script.join("Script_P.pak"), "of another size").unwrap();
    assert_eq!(go(&[&red, &script]).live, Some(Err(Kept::AtStart(vec!["Script_P".into()]))));

    // nothing changed: nothing is asked of the game
    let n = stand.looks.get();
    go(&[&red]);
    go(&[&red]);
    assert!(stand.looks.get() - n <= 3, "{}", stand.looks.get() - n);

    // the player reloaded the world in its window: a change waits for the next time
    stand.world.set(true);
    assert_eq!(go(&[&red, &blue]).live, Some(Err(Kept::World)));
    let s = go(&[&blue]);
    assert_eq!(s.live, Some(Err(Kept::World)));
    // the next run of the game starts over, with the settings of a start
    stand.world.set(false);
    stand.loaded.borrow_mut().clear();
    fs::remove_file(stand.win.join("Anomaly/config/pak-mods.json")).unwrap();
    let fresh = apply_in(&at, &lib, &[blue.clone(), script.clone()], Some(&playing(&stand, 8, &data))).unwrap();
    assert_eq!(fresh.live, Some(Err(Kept::AtStart(vec!["Script_P".into()]))));
    assert_eq!(loaded(), ["Blue_P.pak"]);
    // gachamod was closed and opened while the game runs (another number stands for what it forgot): it can still turn one off
    assert!(playing(&stand, 9, &data).drop(&at.dir.join("Blue_P.pak")).is_ok() && loaded().is_empty());
}

/// The plugin draws all that changed since its last look or nothing of it: Zero couldn't be drawn again out of her own look, and with her
/// four others kept theirs when the profile changed (2026-12-25).
#[test]
fn each_character_changes_on_its_own() {
    let t = Tmp::new("anomaly-steps");
    let (data, win) = (t.0.join("data"), t.0.join("Win64"));
    fs::create_dir_all(win.join("Anomaly/config")).unwrap();
    fs::create_dir_all(anomaly::mods_dir(&data)).unwrap();
    let of = |who: &str, what: &str| format!("HT/Content/Characters/Player/{who}/{what}.uasset");
    let set = |n: &str, files: &[String]| t.set(&format!("lib/{n}"), &format!("{n}_P"), &files.iter().map(String::as_str).collect::<Vec<_>>());
    let anby = set("Anby", &[of("051_female", "player_051_female_skin")]);
    let sword = set("Sword", &[of("051_female", "player_051_weapon/weapon"), of("EF_Wpn", "sword")]);
    let endmin = set("Endmin", &[of("051_female", "player_051_female_skin")]);
    let (red, look) = (set("Red", &[of("004_lacrimosa", "skin")]), set("Look", &["HT/Content/Shared/look.uasset".to_string()]));
    let stand = std::rc::Rc::new(Stand { win: win.clone(), dir: anomaly::mods_dir(&data), scripts: "Script_P.pak", broken: "Bad_P.pak", loaded: Default::default(), failed: Default::default(), waits: Default::default(), world: Default::default(), looks: Default::default() });
    let (at, lib) = (Place::anomaly(&data), Library::default());
    let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let go = |on: &[&PathBuf]| {
        seen.borrow_mut().clear();
        let lay: Lay = [&anby, &sword, &endmin, &red, &look].iter().map(|m| (m.to_path_buf(), on.contains(m))).collect();
        let (s, l) = (stand.clone(), seen.clone());
        let game = anomaly::Game::new(Box::new(move |what| {
            if what == "pak reload" { s.look(); l.borrow_mut().push(s.loaded.borrow().iter().map(|n| n.trim_end_matches("_P.pak")).collect::<Vec<_>>().join(" ")); }
            Ok(s.says())
        }), Duration::ZERO, 7, win.clone(), anomaly::mods_dir(&data));
        assert_eq!(apply_lay(&at, &lib, &lay, Some(&game)).unwrap().live, Some(Ok(())));
        let l = seen.borrow().clone();
        l
    };
    // what belongs to nobody is there before the first who may need it. A weapon goes with whose it is
    let all = go(&[&endmin, &sword, &red, &look]);
    assert!(all == ["Endmin Look Sword", "Endmin Look Red Sword"] || all == ["Look Red", "Endmin Look Red Sword"], "{all:?}");
    // one skin for another of the same character is one look, never a moment with neither
    assert_eq!(go(&[&anby, &red, &look]), ["Anby Look Red"]);
    // and it stays until the last one that may need it is gone
    let none = go(&[]);
    assert!(none == ["Anby Look", ""] || none == ["Look Red", ""], "{none:?}");
    assert_eq!(go(&[&red]), ["Red"]);

    // it stops answering at the first of them: the whole change is written down all the same
    let lay: Lay = [&anby, &sword, &endmin, &red, &look].iter().map(|m| (m.to_path_buf(), [&anby, &look].contains(m))).collect();
    let there = stand.clone();
    let deaf = anomaly::Game::new(Box::new(move |what| if what == "pak reload" { Err("gone".into()) } else { Ok(there.says()) }), Duration::ZERO, 7, win.clone(), anomaly::mods_dir(&data));
    assert!(matches!(apply_lay(&at, &lib, &lay, Some(&deaf)).unwrap().live, Some(Err(Kept::Failed(_)))));
    stand.look();
    assert_eq!(stand.loaded.borrow().iter().cloned().collect::<Vec<_>>(), ["Anby_P.pak", "Look_P.pak"]);
}

/// Mods that are off lie in Anomaly's folder too, so a click changes no file there. A file that comes or goes makes the plugin draw every mod
/// again at once, and none of them when one can't be: the owner's red dress stayed on that way (2026-12-25).
#[test]
fn a_click_changes_no_file_in_anomalys_folder() {
    let t = Tmp::new("anomaly-ready");
    let (data, win) = (t.0.join("data"), t.0.join("Win64"));
    fs::create_dir_all(win.join("Anomaly/config")).unwrap();
    fs::create_dir_all(anomaly::mods_dir(&data)).unwrap();
    let set = |n: &str, stem: &str| t.set(&format!("lib/{n}"), stem, &[COAT]);
    // two of them have the same file name
    let (red, blue, twin) = (set("Red", "Dress_P"), set("Blue", "Blue_P"), set("Twin", "Dress_P"));
    let stand = std::rc::Rc::new(Stand { win: win.clone(), dir: anomaly::mods_dir(&data), scripts: "Script_P.pak", broken: "Bad_P.pak", loaded: Default::default(), failed: Default::default(), waits: Default::default(), world: Default::default(), looks: Default::default() });
    let (at, lib) = (Place::anomaly(&data), Library::default());
    let lay = |on: &[&PathBuf]| -> Lay { [&red, &blue, &twin].iter().map(|m| (m.to_path_buf(), on.contains(m))).collect() };
    let go = |on: &[&PathBuf]| apply_lay(&at, &lib, &lay(on), Some(&playing(&stand, 7, &data))).unwrap();
    let loaded = || stand.loaded.borrow().iter().cloned().collect::<Vec<_>>();
    let files = || fs::read_dir(&at.dir).unwrap().flatten().filter(|e| e.file_name() != LIST).map(|e| (e.file_name(), e.metadata().unwrap().modified().unwrap())).collect::<BTreeSet<_>>();

    // before the start: all of them are there, and only one is on
    apply_lay(&at, &lib, &lay(&[&red]), None).unwrap();
    let before = files();
    assert_eq!(before.len(), 9);
    assert_eq!(read_list(&at.dir.join(LIST)).off, ["2_Dress_P.pak", "Blue_P.pak"].map(String::from).into());
    anomaly::write_settings(&win, &at.dir, &BTreeSet::new(), &BTreeSet::new()).unwrap();
    stand.look();
    assert_eq!(loaded(), ["Dress_P.pak"]);

    // one for another: one look at the folder, so the character is drawn once, and no file came or went
    let n = stand.looks.get();
    let s = go(&[&blue]);
    assert_eq!((s.live, s.added, s.removed, s.busy, stand.looks.get() - n), (Some(Ok(())), 0, 0, 0, 1));
    assert_eq!((loaded(), files()), (vec!["Blue_P.pak".to_string()], before.clone()));
    // off, and nothing in its place
    assert_eq!(go(&[]).live, Some(Ok(())));
    assert!(loaded().is_empty() && files() == before);
    // nothing changed: nothing is asked of the game
    let n = stand.looks.get();
    assert_eq!((go(&[]).live, stand.looks.get()), (Some(Ok(())), n));
    // both of one name, under the names they had
    assert_eq!(go(&[&twin, &red]).live, Some(Ok(())));
    assert_eq!((loaded(), files()), (vec!["2_Dress_P.pak".to_string(), "Dress_P.pak".to_string()], before.clone()));
    // gachamod was closed meanwhile and the game starts again: what is on is on, and nothing else
    stand.loaded.borrow_mut().clear();
    anomaly::write_settings(&win, &at.dir, &BTreeSet::new(), &BTreeSet::new()).unwrap();
    stand.look();
    assert_eq!(loaded(), ["2_Dress_P.pak", "Dress_P.pak"]);

    // the game holds one it was told to let go
    stand.world.set(true);
    assert_eq!(go(&[&red]).live, Some(Err(Kept::World)));
}

/// A mod inside another one is there once.
#[test]
fn a_mod_in_a_mod_lies_there_once() {
    let t = Tmp::new("nested-ready");
    let (outer, inner) = (t.set("lib/Outer", "Coat_P", &[COAT]), t.set("lib/Outer/Hat", "Hat_P", &[COAT]));
    let names = |lay: &Lay| { let (from, off) = lay_out(lay, false); (from.into_keys().filter(|n| n.ends_with(".pak")).collect::<Vec<_>>(), off.into_iter().collect::<Vec<_>>()) };
    assert_eq!(names(&vec![(outer.clone(), false), (inner.clone(), false)]), (vec!["Coat_P.pak".into(), "Hat_P.pak".into()], vec!["Coat_P.pak".to_string(), "Hat_P.pak".into()]));
    assert_eq!(names(&vec![(inner.clone(), true), (outer.clone(), false)]).1, ["Coat_P.pak"]);
    assert_eq!(names(&vec![(outer, true), (inner, true)]).1.len(), 0);
}

/// Anomaly passes over "tank" in a name without a word: a tank top gets past it, a tank keeps its name.
#[test]
fn a_tank_top_is_no_tank() {
    let t = Tmp::new("tank-top");
    assert_eq!(laid(&t.set("lib/Top", "Nanally_TankTop_Tank_P", &[COAT])), ["Nanally_Ta_nkTop_Ta_nk_P"]);
    assert_eq!(laid(&t.set("lib/Panzer", "PANZER_99_P", &["/Game/Vehicles/Vehicle_045/SK_Body"])), ["PANZER_99_P"]);
}

/// Who the player plays: from the world to the name of what they move, as the game's answers look.
#[test]
fn anomaly_says_who_the_player_plays() {
    use std::cell::RefCell;
    let profile = serde_json::json!({ "layout": { "world.gameInstance": 560, "gameInstance.localPlayers": 56, "localPlayer.controller": 48, "controller.pawn": 776, "object.class": 16, "object.nameOffset": 24 } });
    let asked = RefCell::new(Vec::new());
    let ask = |what: &str| {
        asked.borrow_mut().push(what.to_string());
        Some(match what {
            "ue" => serde_json::json!({ "ok": true, "symbols": [{ "id": "ue5.FNamePool", "available": true, "address": "0x1" }, { "id": "ue5.GWorld", "available": true, "address": "0x7FF6A0" }] }),
            "chain 0x7FF6A0 560 56 0 48 776 16 24" => serde_json::json!({ "ok": true, "address": "0x2A8" }),
            "read 0x2A8 4" => serde_json::json!({ "ok": true, "bytes": "d2 04 01 00" }),
            "ue fname 66770" => serde_json::json!({ "ok": true, "value": "player_036_zankou_C" }),
            _ => return None,
        })
    };
    let mut world = None;
    for _ in 0..2 { assert_eq!(anomaly::who_moves(&ask, &|| Some(profile.clone()), &mut world), Some(Some("player_036_zankou_C".into()))); }
    assert_eq!(asked.borrow().iter().filter(|a| *a == "ue").count(), 1, "the way is worked out once for a run of the game");
    // a profile without one of the places, and a game that is still loading
    assert_eq!(anomaly::who_moves(&ask, &|| Some(serde_json::json!({ "layout": {} })), &mut None), None);
    assert_eq!(anomaly::who_moves(&|w| if w == "ue" { ask(w) } else { Some(serde_json::json!({ "ok": false, "error": "pointer chain could not be resolved" })) }, &|| Some(profile.clone()), &mut None), Some(None));
    // no answer says nothing about who is played
    assert_eq!(anomaly::who_moves(&|w| if w == "ue" { ask(w) } else { None }, &|| Some(profile.clone()), &mut None), None);

    assert_eq!(anomaly::character_in("player_036_zankou_C"), Some(("036", "zankou")));
    assert_eq!(anomaly::character_in("Player_051_female_C"), Some(("051", "female")));
    for other in ["Vehicle_014_C", "DefaultPawn", "player_controller_C", "", "Spielerfigur_ä"] { assert_eq!(anomaly::character_in(other), None, "{other}"); }
    let m = crate::aliases::Matcher::new("nte", &["Zero (F)".to_string(), "Zero (M)".into(), "Lacrimosa".into(), "Zankou".into(), "Nitsa".into()]);
    let named = |n: &str, name: &str| m.by_id(n).or_else(|| m.exact(name));
    assert_eq!([named("036", "x"), named("051", "female"), named("046", "male"), named("091", ""), named("999", "nitsa"), named("999", "nobody")],
        [Some("Zankou".to_string()), Some("Zero (F)".into()), Some("Zero (M)".into()), Some("Lacrimosa".into()), Some("Nitsa".into()), None]);
}

/// Anomaly's pipe is one end that is closed and made anew after every answer (its diagnostic_pipe_service.cpp, `RunLoop`), so the next question
/// often finds none for a moment. Four of them come right after each other here.
#[cfg(windows)]
#[test]
fn a_line_that_is_made_anew_after_every_answer_still_answers() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let name = format!(r"\\.\pipe\LOCAL\gachamod-test-{}", std::process::id());
    let theirs = name.clone();
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
    rt.spawn(async move {
        loop {
            let mut end = tokio::net::windows::named_pipe::ServerOptions::new().create(&theirs).unwrap();
            end.connect().await.unwrap();
            let (mut said, mut part) = (Vec::new(), [0u8; 64]);
            while !said.contains(&b'\n') { match end.read(&mut part).await { Ok(0) | Err(_) => break, Ok(n) => said.extend_from_slice(&part[..n]) } }
            let _ = end.write_all(format!("{{\"ok\":true,\"said\":{}}}\n", serde_json::to_string(String::from_utf8_lossy(&said).trim()).unwrap()).as_bytes()).await;
            let _ = end.flush().await;
            tokio::time::sleep(Duration::from_millis(1)).await;
            let _ = end.disconnect();
            drop(end);
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    });
    std::thread::sleep(Duration::from_millis(100));
    let all = (0..120).filter(|i| tool::ask(&name, format!("chain {i}\n"), Duration::from_millis(1500)).is_ok_and(|v| v["said"] == format!("chain {i}").as_str())).count();
    assert_eq!(all, 120);
    // and where nobody listens that is known soon
    let begun = Instant::now();
    assert!(tool::ask(&format!("{name}-none"), "ping\n".into(), Duration::from_millis(1500)).is_err());
    assert!(begun.elapsed() < Duration::from_millis(600));
}

/// The characters by the names the game has for them. Every folder here is in the installed game (1.0.1): its files carry the hash of each
/// full name, and that of "/Game/ArtRes/CharRes/Hero/<folder>/Default/Role/Meshes/Combat/SK_<folder>Default_C_Body01" is among them.
#[test]
fn silver_palaces_own_names_are_known() {
    let roster = crate::aliases::table("sp").characters.iter().map(|c| c.name.clone()).collect::<Vec<_>>();
    let m = crate::aliases::Matcher::new("sp", &roster);
    let theirs = [("Alf", "Alf"), ("Argos", "Argos"), ("Ashley", "Cinderella"), ("Bentham", "Bentham"), ("Cordelia", "Cordelia"), ("Cynthia", "Cynthia II"), ("Faessy", "Feys"),
        ("Firtho", "Firtho"), ("Gratia", "Gratia"), ("Grimm", "Grimm"), ("Guna", "Gucia"), ("Hugin", "Hugin"), ("Lisa", "Captain Kaboom"), ("Lorin", "Lorin"), ("Morgane", "Morgane"),
        ("Munin", "Munin"), ("Rex", "Rex"), ("Rosy", "Red Rose"), ("Skink", "Skink"), ("Susan", "Susan"), ("Tinsley", "Tinsley")];
    for (folder, name) in theirs { assert_eq!(m.exact(folder).as_deref(), Some(name), "{folder}"); }
    assert_eq!(theirs.len(), roster.len(), "a character without the game's name for it");
}

/// An answer of the runtime in third-party/silverium.
fn who(class: &str, meshes: &[&str]) -> serde_json::Value {
    serde_json::json!({ "ok": true, "pid": 7, "class": class, "object": class, "meshes": meshes.iter().map(|m| format!("/Game/ArtRes/{m}")).collect::<Vec<_>>() })
}

#[test]
fn silverium_says_who_the_player_plays() {
    let said = |v: serde_json::Value| silverium::who_in(&v, &[3, 7]);
    let part = |who: &str, p: &str| format!("CharRes/Hero/{who}/Default/Role/Meshes/Combat/SK_{who}Default_C_{p}");
    let (body, face, hair, dog) = (part("Firtho", "Body01"), part("Firtho", "Face01"), part("firtho", "Hair01"), part("Alf", "Body01"));
    // the body under the clothes is one of the game's basic ones, and somebody else's part may hang on it
    let basic = "ExperimentBody/CharRes/Hero/Maiden/Default/Role/Meshes/Combat/SK_MaidenDefault_C_Body01";
    let plays = said(who("SPCharacter", &[basic, &dog, &body, &face, &hair])).unwrap();
    assert_eq!(plays, "SPCharacter (Firtho, Maiden, Alf)");
    assert_eq!(silverium::heroes_in(&plays).collect::<Vec<_>>(), ["Firtho", "Maiden", "Alf"]);
    assert_eq!(said(who("", &[])).as_deref(), Some(""), "nobody");
    let car = said(who("SPVehiclePawn", &["CharRes/Vehicle/Car01/SK_Car01"])).unwrap();
    assert_eq!(car, "SPVehiclePawn [/Game/ArtRes/CharRes/Vehicle/Car01/SK_Car01]");
    assert_eq!(silverium::heroes_in(&car).count(), 0);
    // no answer isn't nobody: another process, Silverium's own runtime, one that is looking
    let mut other = who("SPCharacter", &[&body]);
    other["pid"] = 8.into();
    assert_eq!(said(other), None);
    for e in ["Unknown command: who", "busy"] { assert_eq!(said(serde_json::json!({ "ok": false, "error": e })), None); }
}

/// There is one place for who is on screen in each game (`PLAYS`): the tests that write there take turns.
static ON_SCREEN: Mutex<()> = Mutex::new(());

/// From the question to the character, over a pipe that works as the runtime's does (`RuntimeWorkerThreadProc`): whole messages, a new end
/// as soon as somebody took the last one, each question on its own, and the end closed after the answer.
#[cfg(windows)]
#[test]
fn silver_palace_marks_who_is_played() {
    let _alone = ON_SCREEN.lock().unwrap_or_else(|e| e.into_inner());
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::windows::named_pipe::{PipeMode, ServerOptions};
    let t = Tmp::new("sp-who");
    let db: Shared = std::sync::Arc::new(Mutex::new(Db::open(&t.0.join("gachamod.sqlite")).unwrap()));
    let pipe = format!(r"\\.\pipe\gachamod-test-who-{}", std::process::id());
    let now: std::sync::Arc<Mutex<(serde_json::Value, u64)>> = std::sync::Arc::new(Mutex::new((serde_json::Value::Null, 0)));
    let (theirs, says) = (pipe.clone(), now.clone());
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    rt.spawn(async move {
        let new = || ServerOptions::new().pipe_mode(PipeMode::Message).create(&theirs).unwrap();
        let mut next = new();
        loop {
            next.connect().await.unwrap();
            let mut end = std::mem::replace(&mut next, new());
            let says = says.clone();
            tokio::spawn(async move {
                let mut asked = vec![0u8; 65536];
                let n = end.read(&mut asked).await.unwrap();
                let (v, slow) = says.lock().unwrap().clone();
                tokio::time::sleep(Duration::from_millis(slow)).await;
                let v = if serde_json::from_slice::<serde_json::Value>(&asked[..n]).unwrap()["cmd"] == "who" { v } else { serde_json::json!({ "ok": false, "error": "Unknown command" }) };
                let _ = end.write_all(format!("{v}\n").as_bytes()).await;
                let _ = end.flush().await;
                // the other side has read it before the end goes (FlushFileBuffers)
                tokio::time::sleep(Duration::from_millis(20)).await;
                let _ = end.disconnect();
            });
        }
    });
    std::thread::sleep(Duration::from_millis(100));
    let set = |v: serde_json::Value, slow| *now.lock().unwrap() = (v, slow);
    // as `ask_who_plays` does it
    let ask = || silverium::who_on(&pipe, &[7]).is_some_and(|s| note_who(&db, "sp", s));
    let marked = || plays("sp").expect("it was asked").first().cloned();
    let wears = |f: &str| who("SPCharacter", &[&format!("CharRes/Hero/{f}/Default/Role/Meshes/Combat/SK_{f}Default_C_Body01")]);

    set(wears("Rosy"), 0);
    assert!(ask() && marked().as_deref() == Some("Red Rose"));
    assert!(!ask(), "the same one is no news");
    for (folder, name) in [("Hugin", "Hugin"), ("Munin", "Munin"), ("Guna", "Gucia")] { set(wears(folder), 0); assert!(ask()); assert_eq!(marked().as_deref(), Some(name)); }
    // in a car it's still the one who got in
    set(who("SPVehiclePawn", &[]), 0);
    assert!(!ask() && marked().as_deref() == Some("Gucia"));
    // busy, Silverium's own runtime, and an answer that takes too long: the last good one stays
    for (v, slow) in [(serde_json::json!({ "ok": false, "error": "busy" }), 0), (serde_json::json!({ "ok": false, "error": "Unknown command: who" }), 0), (wears("Alf"), 1800)] {
        set(v, slow);
        assert!(!ask());
        assert_eq!(marked().as_deref(), Some("Gucia"));
    }
    set(who("", &[]), 0);
    assert!(ask() && marked().is_none(), "nobody, while the game loads");
    set(who("SPCharacter", &["CharRes/Hero/Somebody/Default/Role/Meshes/Combat/SK_Body"]), 0);
    assert!(!ask() && marked().is_none(), "a class or a figure gachamod doesn't know is nobody it could mark");
    // a film: nobody is played, and the models that are drawn say who is on screen
    let mut film = who("", &[]);
    film["drawn"] = ["Rosy", "Maiden", "Alf"].map(|f| format!("/Game/ArtRes/CharRes/Hero/{f}/Default/Role/Meshes/Combat/SK_{f}Default_C_Body01")).to_vec().into();
    set(film, 0);
    assert!(ask());
    assert_eq!(plays("sp").unwrap(), ["Red Rose", "Alf"]);
    // questions close together each get their answer
    set(wears("Lisa"), 0);
    assert_eq!((0..100).filter(|_| silverium::who_on(&pipe, &[7]).is_some_and(|s| s.moves == "SPCharacter (Lisa)")).count(), 100);
    // and what one game says isn't about the other
    assert!(ask() && marked().as_deref() == Some("Captain Kaboom"));
    note_who(&db, "sp-other", Seen::default());
    assert_eq!(marked().as_deref(), Some("Captain Kaboom"));
}

/// gachamod's build of the runtime takes the place of the one gachamod put into the game, never of one that Silverium's own app put there, and
/// both go out again.
#[test]
fn the_runtime_with_the_question_goes_in() {
    let t = Tmp::new("sp-own");
    let (data, game) = (t.0.join("data"), t.0.join("SilverPalace"));
    let (win, mods) = (silverium::beside_exe(&game), silverium::mods_dir(&game));
    fs::create_dir_all(&mods).unwrap();
    let build = |n: u32| fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../third-party/silverium/SilveriumRuntime-2.1.0-gachamod{n}.asi"))).unwrap();
    let (older, ours) = (build(1), build(2));
    let asi = win.join("SilveriumRuntime.asi");
    fs::write(&asi, &ours).unwrap();
    assert!(silverium::other(&game).is_none(), "gachamod's build is no other loader");
    fs::write(mods.join("gachamod-silverium.json"), r#"{"files":["SilveriumRuntime.asi"]}"#).unwrap();
    assert_eq!(silverium::take_out(&game), 0);
    assert!(!asi.exists());
    // and it is the one gachamod looks for
    assert!(!silverium::tells_who_soon(&data));
    fs::create_dir_all(data.join("silverium")).unwrap();
    fs::write(data.join("silverium/SilveriumRuntime-2.1.0-gachamod1.asi"), &older).unwrap();
    assert!(!silverium::tells_who_soon(&data), "the one before is loaded again");
    fs::write(data.join("silverium/SilveriumRuntime-2.1.0-gachamod2.asi"), &ours).unwrap();
    assert!(silverium::tells_who_soon(&data));

    // the build before this one is in the game: known, whole and taken out (that the new one takes its place: silveriums_files_go_in_and_out)
    fs::create_dir_all(&mods).unwrap();
    fs::write(&asi, &older).unwrap();
    fs::write(mods.join("gachamod-silverium.json"), r#"{"files":["SilveriumRuntime.asi"]}"#).unwrap();
    assert!(silverium::other(&game).is_none(), "it is no other loader");
    fs::File::create(win.join("winmm.dll")).unwrap().set_len(7_920_488).unwrap();
    fs::write(win.join("SilveriumPatterns.json"), "{}").unwrap();
    assert!(silverium::whole(&game));
    assert_eq!(silverium::take_out(&game), 0);
    assert!(!asi.exists() && !mods.exists());
}

/// Who is played is read by code that has the database locked, and working out the name needs the database: neither may wait for the
/// other. On 2026-12-25 they did, and every command after that hung.
#[test]
fn who_plays_never_waits_for_the_database() {
    let _alone = ON_SCREEN.lock().unwrap_or_else(|e| e.into_inner());
    let t = Tmp::new("who-plays");
    fs::create_dir_all(&t.0).unwrap();
    let db: Shared = std::sync::Arc::new(Mutex::new(Db::open(&t.0.join("gachamod.sqlite")).unwrap()));
    let (held, theirs) = (db.lock().unwrap(), db.clone());
    let asks = std::thread::spawn(move || note_who(&theirs, "nte", Seen { moves: "player_036_zankou_C".into(), drawn: None }));
    // long enough for it to get to the database
    std::thread::sleep(Duration::from_millis(300));
    let (tx, rx) = channel();
    std::thread::spawn(move || tx.send(plays("nte")));
    assert!(rx.recv_timeout(Duration::from_secs(5)).is_ok(), "waits for the one that waits for the database");
    drop(held);
    assert!(asks.join().unwrap());
    assert!(plays("nte").is_some());
}

/// A mod the game is still loading isn't one it won't take.
#[test]
fn on_its_way_isnt_refused() {
    struct Loads(Option<bool>);
    impl Swap for Loads {
        fn mounted(&self) -> std::result::Result<Vec<String>, Kept> { Ok(Vec::new()) }
        fn add(&self, _: &Path) -> std::result::Result<(), Kept> { Ok(()) }
        fn drop(&self, _: &Path) -> std::result::Result<(), Kept> { Ok(()) }
        fn show(&self) -> std::result::Result<(), Kept> { Ok(()) }
        fn wont(&self, _: &Path) -> Option<bool> { self.0 }
    }
    let t = Tmp::new("on-its-way");
    let data = t.0.join("data");
    fs::create_dir_all(&data).unwrap();
    let (_, _, db) = everness_in(&t, "Client/WindowsNoEditor/HT", Db::open(&data.join("gachamod.sqlite")).unwrap());
    t.set("lib/Coat", "Coat_P", &[COAT]);
    crate::library::scan(&db, "nte").unwrap();
    db.lock().unwrap().set_setting(anomaly::SETTING, "1").unwrap();
    let j = job(&db.lock().unwrap(), "nte", true).unwrap().unwrap();
    let count = |g: &Loads| { let (out, coming) = j.not_in(g); (out.len(), coming.len()) };
    assert_eq!((count(&Loads(Some(false))), count(&Loads(Some(true)))), ((0, 1), (1, 0)));
}

/// A switcher that is busy with the last change is asked again, and one that isn't there is believed at once.
#[test]
fn busy_isnt_gone() {
    use std::cell::Cell;
    let ready = |v: &serde_json::Value| (v["mode"] == "hot").then(|| v["available"] == true);
    let asked = Cell::new(0);
    let ask = |_| { asked.set(asked.get() + 1); match asked.get() { 1 => Err("no answer".to_string()), 2 => Err("every end is in use".into()), 3 => Ok(serde_json::json!({ "mode": "hot", "available": false })), _ => Ok(serde_json::json!({ "mode": "hot", "available": true })) } };
    assert!(tool::greet(Duration::from_secs(20), &ask, &ready).is_ok());
    assert_eq!(asked.get(), 4);
    let t0 = std::time::Instant::now();
    assert_eq!(tool::greet(Duration::from_secs(20), &|_| Ok(serde_json::json!({ "mode": "compatibility" })), &ready), Err(tool::Away::NotThere));
    assert_eq!(tool::greet(Duration::from_millis(300), &|_| Err("no answer".into()), &ready), Err(tool::Away::Busy));
    assert!(t0.elapsed() < Duration::from_secs(5));
}
#[test]
#[cfg(windows)]
fn a_line_nobody_has_open_says_so() {
    let (none, t0) = (r"\\.\pipe\gachamod-test-nobody", std::time::Instant::now());
    assert_eq!(tool::greet(Duration::from_secs(20), &|wait| tool::ask(none, "{}".into(), wait), &|_| Some(true)), Err(tool::Away::NotThere));
    assert!(t0.elapsed() < Duration::from_secs(2));
}

/// The change that was lost on 2026-12-25: the switcher didn't say what it has, the list was written as if it had heard, and nobody
/// asked again. Nothing goes in on a guess, the next round puts all of it right, and only that counts as done.
#[test]
fn a_change_the_game_didnt_hear_goes_in_the_next_time() {
    struct Deaf(std::cell::RefCell<Vec<String>>, bool);
    impl Swap for Deaf {
        fn version(&self) -> String { "1".into() }
        fn mounted(&self) -> std::result::Result<Vec<String>, Kept> { if self.1 { Err("no answer".into()) } else { Ok(Vec::new()) } }
        fn add(&self, pak: &Path) -> std::result::Result<(), Kept> { self.0.borrow_mut().push(pak.file_name().unwrap().to_string_lossy().into_owned()); Ok(()) }
        fn drop(&self, _: &Path) -> std::result::Result<(), Kept> { panic!("dropped on a guess") }
        fn show(&self) -> std::result::Result<(), Kept> { Ok(()) }
    }
    let t = Tmp::new("didnt-hear");
    let (game, coat) = (t.game(), t.set("lib/Coat", "Coat_P", &[COAT]));
    let (at, lib) = (Place::silverium(&game), Library { mods: t.0.join("lib"), ..Default::default() });
    let deaf = Deaf(Default::default(), true);
    let lost = apply_in(&at, &lib, &[coat.clone()], Some(&deaf)).unwrap();
    assert_eq!((lost.live, deaf.0.borrow().len()), (Some(Err(Kept::Failed("no answer".into()))), 0));
    let hears = Deaf(Default::default(), false);
    let done = apply_in(&at, &lib, &[coat], Some(&hears)).unwrap();
    assert_eq!((done.live, hears.0.borrow().clone()), (Some(Ok(())), vec!["Coat_P.pak".to_string()]));
}

/// Nothing goes in: this isn't about one mod.
#[test]
fn anomaly_that_cant_load_anything_says_why() {
    let t = Tmp::new("anomaly-none");
    let (data, win) = (t.0.join("data"), t.0.join("Win64"));
    fs::create_dir_all(win.join("Anomaly/config")).unwrap();
    fs::create_dir_all(&data).unwrap();
    let game = anomaly::Game::new(Box::new(|_| Ok(serde_json::json!({ "mode": "hot", "available": true, "mods": [], "lastError": "signature support is unavailable" }))), Duration::ZERO, 9, win.clone(), anomaly::mods_dir(&data));
    let red = t.set("lib/Red", "Red_P", &[COAT]);
    assert_eq!(apply_in(&Place::anomaly(&data), &Library::default(), &[red], Some(&game)).unwrap().live, Some(Err("signature support is unavailable".into())));
    assert!(!game.works());
    // a refusal in its own words
    let no = anomaly::Game::new(Box::new(|_| Ok(serde_json::json!({ "ok": false, "error": "pak mod runtime is unavailable" }))), Duration::ZERO, 9, win, anomaly::mods_dir(&data));
    assert_eq!(no.mounted(), Err("pak mod runtime is unavailable".into()));
}

#[test]
fn everness_with_its_switcher() {
    let t = Tmp::new("nte-switch");
    // the real game can be open beside the tests
    crate::launch::TEST_PROCS.with(|p| *p.borrow_mut() = Some(vec![]));
    // the mods are in gachamod's own folder then, and tests share the one of a database in memory
    let data = t.0.join("data");
    fs::create_dir_all(&data).unwrap();
    let (game, ht, db) = everness_in(&t, "Client/WindowsNoEditor/HT", Db::open(&data.join("gachamod.sqlite")).unwrap());
    t.set("lib/Coat", "Coat_P", &[COAT]);
    crate::library::scan(&db, "nte").unwrap();
    let set = |k: &str, v: &str| db.lock().unwrap().set_setting(k, v).unwrap();
    let state = || crate::games::list(&db.lock().unwrap()).unwrap().into_iter().find(|g| g.id == "nte").unwrap();
    let (tilde, live) = (ht.join("Content/Paks/~mods"), anomaly::mods_dir(&data));
    sync(&db, "nte", true).unwrap();
    assert_eq!(listed(&tilde).len(), 4);

    // on: the mods move out of the game's folder, and gachamod's own loader makes room
    set(anomaly::SETTING, "1");
    set(sigcheck::SETTING, "1");
    assert!(switches(&db.lock().unwrap(), "nte") && !own_loader(&db.lock().unwrap(), "nte"));
    sync(&db, "nte", true).unwrap();
    assert!(!tilde.exists());
    assert_eq!(listed(&live), ["Coat_P.pak", "Coat_P.ucas", "Coat_P.utoc", "gachamod.json"]);
    assert_eq!(state().loader_seen.as_deref(), Some("Anomaly"));
    assert_eq!(state().reload_key, "", "there is no key to press");
    // off: its files stay, marked as off, and the game's folder has them neither way
    let coat = crate::library::list(&db.lock().unwrap(), "nte").unwrap()[0].id.clone();
    crate::library::set_enabled(&db.lock().unwrap(), "nte", &[coat.clone()], false).unwrap();
    sync(&db, "nte", true).unwrap();
    assert_eq!((listed(&live).len(), read_list(&live.join(LIST)).off.len(), tilde.exists()), (4, 1, false));
    assert!(switcher_status(&db, "nte").unwrap().out.is_empty());
    crate::library::set_enabled(&db.lock().unwrap(), "nte", &[coat], true).unwrap();
    sync(&db, "nte", true).unwrap();
    assert_eq!((listed(&live).len(), read_list(&live.join(LIST)).off.len()), (4, 0));
    assert_eq!(linked(&data), Some(live.clone()), "links take no room, so storage leaves them out");
    let told = fs::read_to_string(data.join(LISTS)).unwrap_or_default();
    assert!(!told.to_lowercase().contains("anomaly"), "{told}");
    let s = switcher_status(&db, "nte").unwrap();
    assert!(s.on && !s.unfit && !s.running && s.live.is_none() && s.other.is_none() && s.out.is_empty());

    // its files aren't on this PC: this start and the next ones go without it, as before
    assert!(before_start(&db, "nte", true).is_err());
    assert!(without_switcher(&db, "nte") && !without_switcher(&db, "nte"));
    assert!(own_loader(&db.lock().unwrap(), "nte"));
    let s = switcher_status(&db, "nte").unwrap();
    assert!(!s.on && s.unfit);
    set(sigcheck::SETTING, "0");
    assert!(before_start(&db, "nte", true).unwrap().is_none());
    sync(&db, "nte", true).unwrap();
    assert_eq!((listed(&tilde).len(), listed(&live).len()), (4, 0));
    // an update of the game gives it another chance
    fs::File::options().write(true).open(ht.join("Binaries/Win64/HTGame.exe")).unwrap().set_modified(UNIX_EPOCH + Duration::from_secs(2_000_000_000)).unwrap();
    assert!(switches(&db.lock().unwrap(), "nte"));

    // Aurora Launcher's folder doesn't take them back while it is on
    fs::create_dir_all(ht.join("Content/Paks/AuroraMods")).unwrap();
    sync(&db, "nte", true).unwrap();
    assert!(listed(&live).len() == 4 && listed(&ht.join("Content/Paks/AuroraMods")).is_empty());

    // everything out
    assert_eq!(leave_game(&db, "nte").unwrap(), 0);
    assert!(listed(&live).is_empty() && !tilde.exists() && !switches(&db.lock().unwrap(), "nte"));
    assert_eq!(listed(&ht.join("Binaries")), ["Win64/HTGame.exe"]);
    assert!(game.join("NTEGlobalLauncher.exe").is_file());
}

/// The real package, from its author's page (31 MB) or from ANOMALY_ZIP: in and out of a made-up game folder. Nothing of it runs.
#[tokio::test]
#[ignore]
async fn anomalys_files_go_in_and_out() {
    let t = Tmp::new("anomaly-files");
    let (_, ht, db) = everness(&t, "Client/WindowsNoEditor/HT");
    let (data, win) = (t.0.join("data"), silverium::beside_exe(&ht));
    match std::env::var_os("ANOMALY_ZIP") {
        Some(z) => anomaly::unpack(&fs::read(z).unwrap(), &data.join("anomaly")).unwrap(),
        None => anomaly::get(&crate::http_client().unwrap(), &data, |_, _| {}).await.unwrap(),
    }
    drop(db);
    assert!(anomaly::here(&data) && anomaly::other(&ht).is_none());
    // a player has the build before: it does its work until the new one is here, which takes its place in the game and on this PC
    let build = |n: u32| (format!("mod-manager-3.2.1-gachamod{n}.dll"), fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../third-party/anomaly/mod-manager-3.2.1-gachamod{n}.dll"))).unwrap());
    let ((new, new_bytes), (old, old_bytes)) = (build(2), build(1));
    let in_game = || fs::read(win.join("Anomaly/plugins/ModManager/plugin.dll")).unwrap();
    let _ = fs::remove_file(data.join("anomaly").join(&new));
    fs::write(data.join("anomaly").join(&old), &old_bytes).unwrap();
    anomaly::place(&data, &ht, false).unwrap();
    assert!(in_game() == old_bytes && anomaly::whole(&ht, false) && anomaly::draws_all_soon(&data));
    anomaly::get(&crate::http_client().unwrap(), &data, |_, _| {}).await.unwrap();
    anomaly::place(&data, &ht, false).unwrap();
    assert!(in_game() == new_bytes && anomaly::whole(&ht, false) && data.join("anomaly").join(&new).is_file() && !data.join("anomaly").join(&old).exists());
    let size = |d: &Path| walkdir::WalkDir::new(d).into_iter().flatten().filter_map(|e| e.metadata().ok()).filter(|m| m.is_file()).map(|m| m.len()).sum::<u64>();
    anomaly::place(&data, &ht, false).unwrap();
    anomaly::place(&data, &ht, false).unwrap();
    println!("kept: {} bytes, in the game: {} bytes\n{}", size(&data), size(&win), listed(&win).join("\n"));
    assert!(anomaly::whole(&ht, false) && !anomaly::whole(&ht, true) && anomaly::other(&ht).is_none());
    // one plugin, and it is the only one on
    assert_eq!(fs::read_dir(win.join("Anomaly/plugins")).unwrap().flatten().map(|e| e.file_name().into_string().unwrap()).collect::<Vec<_>>(), ["ModManager"]);
    let json = |rel: &str| serde_json::from_slice::<serde_json::Value>(&fs::read(win.join("Anomaly").join(rel)).unwrap()).unwrap();
    assert_eq!(json("config/plugin-enablement.json"), serde_json::json!({ "schemaVersion": 1, "defaultEnabled": false, "plugins": { "anomaly.mod-manager": true } }));
    assert!(fs::read_to_string(win.join("Anomaly/anomaly.ini")).unwrap().contains("[Telemetry]\r\nEnabled=0"));
    // its profile of the game with nothing in it but what loading mods needs, each part with what it asks for
    assert!(!win.join("Anomaly/profiles").exists(), "the whole one isn't there to fall back to");
    let all: serde_json::Value = serde_json::from_slice(&fs::read(data.join("anomaly/Anomaly/profiles/nte/nte-current.json")).unwrap()).unwrap();
    let ours = json("profiles-local/nte/mods-only.json");
    let names = |v: &serde_json::Value| v["features"].as_object().unwrap().keys().cloned().collect::<BTreeSet<_>>();
    println!("left out: {:?}", names(&all).difference(&names(&ours)).collect::<Vec<_>>());
    assert_eq!(names(&ours).len(), 9);
    // the mods that are off are written down before the first start, or all of them would load
    assert!(win.join("Anomaly/config/pak-mods.json").is_file());
    for k in ["featureLayoutValidators", "featureDependencies"] { for f in ours[k].as_object().unwrap().keys() { assert!(names(&ours).contains(f)); } }
    for (f, on) in ours["featureDependencies"].as_object().unwrap() { for d in on.as_array().unwrap() { assert!(names(&ours).contains(d.as_str().unwrap()), "{f} needs {d}"); } }
    for f in ours["optionalFeatures"].as_array().unwrap() { assert!(names(&ours).contains(f.as_str().unwrap())); }
    assert_eq!(ours["layout"], all["layout"]);
    // every place in the game it looks up belongs to one of those, and none of them to a fight, a skill or a menu
    let places = |v: &serde_json::Value| v["symbols"].as_object().unwrap().keys().cloned().collect::<BTreeSet<_>>();
    let asked: BTreeSet<String> = ours["features"].as_object().unwrap().values().flat_map(|l| l.as_array().unwrap()).map(|s| s.as_str().unwrap().to_string()).collect();
    println!("places left out: {:?}", places(&all).difference(&places(&ours)).collect::<Vec<_>>());
    assert_eq!(places(&ours), asked);
    assert!(places(&ours).iter().all(|s| s.starts_with("ue5.")) && places(&all).iter().any(|s| s.contains("ApplyDamageToHealth")));
    for c in ours["layoutCandidates"].as_array().unwrap() { for s in c["symbolPatterns"].as_object().unwrap().keys() { assert!(asked.contains(s)); } }

    // what the player answered in its window comes along the next time, what else it wrote goes
    fs::write(win.join("Anomaly/config/platform-settings.json"), "their answers").unwrap();
    fs::create_dir_all(win.join("Anomaly/state")).unwrap();
    fs::write(win.join("Anomaly/state/pak-mod-startup.json"), "{}").unwrap();
    anomaly::place(&data, &ht, true).unwrap();
    assert!(anomaly::whole(&ht, true) && !win.join("Anomaly/state/pak-mod-startup.json").exists());
    assert_eq!(anomaly::take_out(&data), 0);
    assert_eq!(listed(&win), ["HTGame.exe"], "nothing of it is left");
    anomaly::place(&data, &ht, false).unwrap();
    assert_eq!(fs::read_to_string(win.join("Anomaly/config/platform-settings.json")).unwrap(), "their answers");
    // the game holds a file: the rest of the note stays, and it goes the next time
    let held = fs::File::open(win.join("dwmapi.dll")).unwrap();
    let gone = anomaly::take_out(&data);
    drop(held);
    assert!(gone == 0 || win.join("Anomaly/gachamod.json").is_file());
    anomaly::take_out(&data);
    assert_eq!(listed(&win), ["HTGame.exe"]);

    // somebody else's stays: another dwmapi.dll, the player's own Anomaly, a mod loader
    fs::write(win.join("dwmapi.dll"), "theirs").unwrap();
    assert_eq!(anomaly::other(&ht).as_deref(), Some("dwmapi.dll"));
    assert!(anomaly::place(&data, &ht, false).is_err());
    fs::remove_file(win.join("dwmapi.dll")).unwrap();
    fs::create_dir_all(win.join("Anomaly/plugins/GodMode")).unwrap();
    assert_eq!(anomaly::other(&ht).as_deref(), Some("Anomaly"));
    assert!(anomaly::place(&data, &ht, false).is_err());
    anomaly::take_out(&data);
    assert!(win.join("Anomaly/plugins/GodMode").is_dir());
    fs::remove_dir_all(win.join("Anomaly")).unwrap();
    fs::write(win.join("AyakaNTEBypasser.asi"), "theirs").unwrap();
    assert_eq!(anomaly::other(&ht).as_deref(), Some("AyakaNTEBypasser"));
}

/// A page as gachamod's plugin in the game `pid` makes it, for `f`, while `plays` does the plugin's part: it gets the page and the time asked.
#[cfg(windows)]
fn with_a_page(pid: u32, size: usize, plays: impl Fn(&anomaly::Board, u64) + Send + Sync, f: impl FnOnce()) {
    use windows_sys::Win32::System::Memory::{CreateFileMappingW, MapViewOfFile, UnmapViewOfFile, FILE_MAP_ALL_ACCESS, PAGE_READWRITE};
    let name: Vec<u16> = anomaly::Board::name(pid).encode_utf16().chain([0]).collect();
    unsafe {
        let h = CreateFileMappingW(windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE, std::ptr::null(), PAGE_READWRITE, 0, size as u32, name.as_ptr());
        let view = MapViewOfFile(h, FILE_MAP_ALL_ACCESS, 0, 0, size);
        assert!(!h.is_null() && !view.Value.is_null());
        {
            // Windows only gives whole pages of 4 KB, so there is room for all of it
            let (board, over) = (&*view.Value.cast::<anomaly::Board>(), std::sync::atomic::AtomicBool::new(false));
            for (to, n) in [(&board.magic, anomaly::Board::MAGIC), (&board.version, 1), (&board.pid, pid), (&board.state, 1)] { to.store(n, Ordering::Relaxed); }
            std::thread::scope(|s| {
                s.spawn(|| {
                    let mut heard = 0;
                    while !over.load(Ordering::Relaxed) {
                        let asked = board.asked.load(Ordering::Acquire);
                        if asked != heard { heard = asked; plays(board, asked); }
                        std::thread::sleep(Duration::from_millis(1));
                    }
                });
                f();
                over.store(true, Ordering::Relaxed);
            });
        }
        UnmapViewOfFile(view);
        windows_sys::Win32::Foundation::CloseHandle(h);
    }
}
/// The plugin's way to write an answer.
#[cfg(windows)]
fn write_down(b: &anomaly::Board, at: u64, said: &[u8]) {
    b.turn.fetch_add(1, Ordering::SeqCst);
    for (to, c) in b.names.iter().zip(said) { to.store(*c, Ordering::SeqCst); }
    b.length.store(said.len() as u32, Ordering::SeqCst);
    b.answered.store(at, Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(3));
    b.turn.fetch_add(1, Ordering::SeqCst);
}

/// Who the game draws comes from gachamod's plugin in it, over a page of memory. Whatever else is there says nothing, and fast.
#[cfg(windows)]
#[test]
fn the_plugin_says_who_the_game_draws() {
    use anomaly::{drawn_in, Look};
    let size = std::mem::size_of::<anomaly::Board>();
    assert_eq!((size, std::mem::offset_of!(anomaly::Board, asked), std::mem::offset_of!(anomaly::Board, turn), std::mem::offset_of!(anomaly::Board, names)), (1024, 16, 32, 40), "as on_screen.hpp has it");
    // no such process has a number like these: Windows' are multiples of four
    let pid = |n: u32| 0x7000_0001 + n * 4;
    let wait = Duration::from_millis(400);
    let names = |n: &[&str]| Look::Drawn(n.iter().map(|x| x.to_string()).collect());

    // the plugin of before, Anomaly's own, or no game
    let begun = Instant::now();
    assert_eq!(drawn_in(pid(0), wait), Look::CantSay);
    assert!(begun.elapsed() < Duration::from_millis(200));

    // a film with two, then nobody, then many questions in a row, each with the answer to itself
    let turns = std::sync::atomic::AtomicU32::new(0);
    with_a_page(pid(1), size, |b, asked| {
        let n = turns.fetch_add(1, Ordering::SeqCst);
        write_down(b, asked, match n { 0 => "051_female\n036_zankou".into(), 1 => String::new(), n => format!("{:03}_x{n}", n % 1000) }.as_bytes());
    }, || {
        assert_eq!(drawn_in(pid(1), wait), names(&["051_female", "036_zankou"]));
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(drawn_in(pid(1), wait), names(&[]));
        for n in 2..30 {
            std::thread::sleep(Duration::from_millis(20));
            assert_eq!(drawn_in(pid(1), wait), names(&[&format!("{n:03}_x{n}")]));
        }
    });
    // what isn't a name of the game's is no answer, nor is a length that goes past the end
    for said in ["nobody at all", "051_female\n", "51_female", "051_\nx", "051_fe male", "\u{e4}bc_x"] {
        let good = said == "051_female\n";
        with_a_page(pid(2), size, |b, asked| write_down(b, asked, said.as_bytes()), || assert_eq!(drawn_in(pid(2), wait), if good { names(&["051_female"]) } else { Look::CantSay }, "{said}"));
    }
    with_a_page(pid(3), size, |b, asked| { b.length.store(5000, Ordering::SeqCst); b.answered.store(asked, Ordering::SeqCst); }, || assert_eq!(drawn_in(pid(3), wait), Look::CantSay));
    // another process's, another layout, somebody else's page, and one that gave up: known at once
    let odd: [fn(&anomaly::Board); 4] = [|b| b.pid.store(4, Ordering::SeqCst), |b| b.version.store(2, Ordering::SeqCst), |b| b.magic.store(0, Ordering::SeqCst), |b| b.state.store(2, Ordering::SeqCst)];
    for (i, change) in odd.iter().enumerate() {
        with_a_page(pid(4), size, |b, asked| write_down(b, asked, b"051_female"), || {
            let name: Vec<u16> = anomaly::Board::name(pid(4)).encode_utf16().chain([0]).collect();
            unsafe {
                use windows_sys::Win32::System::Memory::{MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, FILE_MAP_ALL_ACCESS};
                let h = OpenFileMappingW(FILE_MAP_ALL_ACCESS, 0, name.as_ptr());
                let view = MapViewOfFile(h, FILE_MAP_ALL_ACCESS, 0, 0, size);
                change(&*view.Value.cast::<anomaly::Board>());
                UnmapViewOfFile(view);
                windows_sys::Win32::Foundation::CloseHandle(h);
            }
            let begun = Instant::now();
            assert_eq!(drawn_in(pid(4), wait), Look::CantSay, "{i}");
            assert!(begun.elapsed() < Duration::from_millis(200));
        });
    }
    // it never answered in this run; it answered a moment ago and the game loads now; it gives up while it is asked
    with_a_page(pid(5), size, |_, _| {}, || assert_eq!(drawn_in(pid(5), wait), Look::CantSay));
    let first = std::sync::atomic::AtomicBool::new(true);
    with_a_page(pid(6), size, |b, asked| if first.swap(false, Ordering::SeqCst) { write_down(b, asked, b"051_female") }, || {
        assert_eq!(drawn_in(pid(6), wait), names(&["051_female"]));
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(drawn_in(pid(6), wait), Look::Busy);
    });
    with_a_page(pid(7), size, |b, _| b.state.store(2, Ordering::SeqCst), || {
        let begun = Instant::now();
        assert_eq!(drawn_in(pid(7), Duration::from_secs(20)), Look::CantSay);
        assert!(begun.elapsed() < Duration::from_secs(5));
    });
}

/// Everybody the game draws is on screen, whoever the player moves: in a film, on a character's page, in a team's picture. One order while
/// they stay, and one's own eyes or a car count as the one the player plays.
#[test]
fn everybody_drawn_is_on_screen() {
    let _alone = ON_SCREEN.lock().unwrap_or_else(|e| e.into_inner());
    let t = Tmp::new("drawn");
    let db: Shared = std::sync::Arc::new(Mutex::new(Db::open(&t.0.join("gachamod.sqlite")).unwrap()));
    let say = |game: &str, moves: &str, drawn: Option<&[&str]>| { note_who(&db, game, Seen { moves: moves.into(), drawn: drawn.map(|d| d.iter().map(|x| x.to_string()).collect()) }); plays(game).unwrap() };
    let sp = |moves: &str, drawn: Option<&[&str]>| say("sp", moves, drawn);
    // a runtime that can't say who is drawn: the played one, as before
    assert_eq!(sp("SPCharacter (Munin)", None), ["Munin"]);
    // in the world with a friend beside, who comes first in the picture
    assert_eq!(sp("SPCharacter (Munin)", Some(&["Lisa", "Munin", "Maiden"])), ["Munin", "Captain Kaboom"]);
    // a film: nobody is played, and somebody else comes in. The one who was there keeps the place
    assert_eq!(sp("", Some(&["Rosy", "Lisa"])), ["Captain Kaboom", "Red Rose"]);
    // a film the played one isn't in, though the game still says they are moved
    assert_eq!(sp("SPCharacter (Munin)", Some(&["Rosy"])), ["Red Rose"]);
    // a character's page
    assert_eq!(sp("", Some(&["Guna"])), ["Gucia"]);
    // through their own eyes, then behind the wheel
    assert_eq!(sp("SPCharacter (Munin)", Some(&[])), ["Munin"]);
    assert_eq!(sp("SPVehiclePawn", Some(&["Lisa"])), ["Munin", "Captain Kaboom"]);
    // a loading screen
    assert!(sp("", Some(&[])).is_empty());
    assert_eq!(say("nte", "", Some(&["051_female", "036_zankou", "999_nobody"])).len(), 2);
}
