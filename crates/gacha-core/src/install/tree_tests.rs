//! Archives as they are on GameBanana, names changed: what a careful player would do with each, and that gachamod does it.

use super::tests::{backups_of, loader_db, test_db, Tmp};
use super::*;
use crate::model::ModSource;

/// Unpacked files of an archive, as (path, text).
fn staged(data: &Path, files: &[(&str, &str)]) -> PathBuf {
    let s = new_staging(data).unwrap();
    for (rel, text) in files {
        let p = s.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }
    s
}

fn page(name: &str, id: u64) -> InstallMeta {
    InstallMeta { name: Some(name.into()), source: Some(ModSource { site: "gamebanana".into(), mod_id: id, ..Default::default() }), ..Default::default() }
}

/// Install as the queue does: a choice between parts is answered with all of them.
fn install(db: &crate::db::Shared, data: &Path, meta: &InstallMeta, files: &[(&str, &str)]) -> InstallOutcome {
    let s = staged(data, files);
    let o = place(db, data, "zzz", &s, meta, &[]).unwrap();
    match o.needs_choice {
        Some(c) if !o.looks => place(db, data, "zzz", &s, meta, &c.into_iter().map(|c| c.key).collect::<Vec<_>>()).unwrap(),
        _ => o,
    }
}

fn parts_of(m: &ModEntry) -> Vec<(String, bool)> { crate::library::parts_in(Path::new(&m.path)).into_iter().map(|p| (p.name, p.enabled)).collect() }
fn on(v: &[(&str, bool)]) -> Vec<(String, bool)> { v.iter().map(|(n, b)| (n.to_string(), *b)).collect() }

/// A mesh drawn the GIMI way, and a WWMI component of one (told apart from the others by its first index).
fn draws(name: &str, hash: &str) -> String { format!("[TextureOverride{name}IB]\nhash = {hash}\nhandling = skip\ndrawindexed = auto\n[TextureOverride{name}Body]\nhash = {hash}\nmatch_first_index = 0\nib = Resource{name}IB\n[Resource{name}IB]\nfilename = {name}.ib\n") }
fn component(hash: &str, first: u32, tex: &str) -> String {
    format!("[TextureOverrideComponent{first}]\nhash = {hash}\nmatch_first_index = {first}\nmatch_index_count = 300\nif $mod_enabled\nhandling = skip\ndrawindexed = 300, {first}, 0\nendif\n[TextureOverrideTexture{first}]\nhash = {tex}\nthis = ResourceTexture{first}\n")
}

/// Parts that share hashes but draw different things all stay on: the pieces of one WWMI mesh and the textures they have in
/// common, and pictures for the menus that all hide the same frame. Before, one shared hash turned all but the first off.
#[test]
fn parts_that_belong_together_stay_on() {
    let t = Tmp::new("treeparts");
    let (db, data) = (test_db(&t.0.join("Mods")), t.0.join("data"));
    let (body, hair, sword) = (component("ce9406a1", 0, "33333333"), component("ce9406a1", 18798, "33333333"), component("77777777", 0, "44444444"));
    let o = install(&db, &data, &page("Whole Outfit", 1), &[("Outfit/mod.ini", &body), ("Hair/mod.ini", &hair), ("Sword/mod.ini", &sword)]);
    assert_eq!(parts_of(&o.installed[0]), on(&[("Hair", true), ("Outfit", true), ("Sword", true)]));
    assert!(o.notes.is_empty(), "{:?}", o.notes);

    let picture = |hash: &str| format!("[TextureOverrideFrame]\nhash = 5e5e5e5e\nhandling = skip\n[TextureOverridePicture]\nhash = {hash}\nthis = ResourcePicture\n[ResourcePicture]\nfilename = p.dds\n");
    let o = install(&db, &data, &page("Menu Pictures", 2), &[("Shop/a.ini", &picture("aaaa0001")), ("Mail/a.ini", &picture("aaaa0002")), ("Map/a.ini", &picture("aaaa0003"))]);
    assert_eq!(parts_of(&o.installed[0]), on(&[("Mail", true), ("Map", true), ("Shop", true)]));
}

/// Two looks of one outfit take turns, in the author's own folder with its readme, and an update leaves the look the player
/// picked. A folder the author shipped turned off starts off.
#[test]
fn looks_take_turns_where_the_author_put_them() {
    let t = Tmp::new("treelooks");
    let (db, data) = (test_db(&t.0.join("Mods")), t.0.join("data"));
    let ini = draws("Fox", "0011aabb");
    let files = [("Fox v2/Fox/Fox.ini", ini.as_str()), ("Fox v2/Fox no tail/Fox.ini", ini.as_str()), ("Fox v2/DISABLED_Glow/Glow.ini", "[TextureOverrideGlow]\nhash = 66666666\nthis = ResourceGlow\n"), ("Fox v2/how to install.txt", "x")];
    let o = install(&db, &data, &page("Fox", 3), &files);
    let m = &o.installed[0];
    assert_eq!(parts_of(m), on(&[("Fox", true), ("Fox no tail", false), ("Glow", false)]));
    assert_eq!(o.notes, ["Turned off 1 part of Fox that change the same things as another part. Switch parts in the mod's details"]);
    assert!(Path::new(&m.path).join("how to install.txt").is_file());

    { let d = db.lock().unwrap(); for (p, to) in [("Fox", false), ("DISABLED Fox no tail", true)] { crate::library::set_part(&d, "zzz", &m.id, p, to).unwrap(); } }
    let o = install(&db, &data, &InstallMeta { replaces: Some(m.id.clone()), ..page("Fox", 3) }, &files);
    assert_eq!(parts_of(&o.installed[0]), on(&[("Fox", false), ("Fox no tail", true), ("Glow", false)]));
}

/// Looks in different folders go side by side, where they can be switched, and folders with the same name say which is which.
#[test]
fn looks_in_different_folders_go_side_by_side() {
    let t = Tmp::new("treedeep");
    let (db, data) = (test_db(&t.0.join("Mods")), t.0.join("data"));
    let (a, b) = (draws("Rain", "0011aabb"), draws("Sun", "2222aabb"));
    let o = install(&db, &data, &page("Coat Edits", 4), &[("Full/Rain/a.ini", &a), ("Full/Sun/a.ini", &b), ("Light/Rain/a.ini", &a), ("Light/Sun/a.ini", &b)]);
    assert_eq!(parts_of(&o.installed[0]), on(&[("Full - Rain", true), ("Full - Sun", true), ("Light - Rain", false), ("Light - Sun", false)]));
}

/// A page is one mod: portraits named after sixty characters are not sixty mods. Skins of different characters are.
#[test]
fn a_page_is_one_mod_unless_it_has_skins_of_several_characters() {
    let t = Tmp::new("treepage");
    let (db, data) = (test_db(&t.0.join("Mods")), t.0.join("data"));
    let face = |h: &str| format!("[TextureOverridePortrait]\nhash = {h}\nthis = ResourceFace\n[ResourceFace]\nfilename = f.dds\n");
    let o = install(&db, &data, &page("Small Portraits", 5), &[("Portraits/Ellen Joe/a.ini", &face("aaaa0001")), ("Portraits/Jane Doe/a.ini", &face("aaaa0002")), ("Portraits/Lucy/a.ini", &face("aaaa0003"))]);
    assert_eq!((o.bundle, o.installed.len()), (false, 1));
    assert!(parts_of(&o.installed[0]).iter().all(|(_, on)| *on));

    let o = install(&db, &data, &page("Summer Pack", 6), &[("Ellen Joe/a.ini", &draws("Ellen", "0011aabb")), ("Jane Doe/a.ini", &draws("Jane", "2222aabb"))]);
    assert!(o.bundle);
    assert_eq!(o.installed.iter().map(|m| m.character.clone().unwrap()).collect::<Vec<_>>(), ["Ellen Joe", "Jane Doe"]);
    // a pack of people in the street, two of whom are called like a character
    let street: Vec<(String, String)> = ["Ellen Joe", "Jane Doe", "Bertha", "Asha", "Blaze", "Old man"].iter().enumerate().map(|(i, n)| (format!("Street/{n}/a.ini"), draws(&n.replace(' ', ""), &format!("77{i}0aabb")))).collect();
    let o = install(&db, &data, &page("Everybody in the street", 10), &street.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect::<Vec<_>>());
    assert_eq!((o.bundle, o.installed.len(), o.installed[0].parts), (false, 1, 6));
    // an ini without a name is read like any other
    assert_eq!(install(&db, &data, &page("Nameless", 12), &[("Bow/.ini", &draws("Bow", "8888aabb")), ("Bow/Bow.ib", "x")]).installed[0].ini_count, 1);
    // filed under a character, it's that character's, whoever a folder in it sounds like
    let o = install(&db, &data, &InstallMeta { character: Some("Ellen Joe".into()), ..page("Ellen as Jane", 9) }, &[("Jane Doe/a.ini", &draws("Body", "3333aabb")), ("Ellen Joe face/a.ini", &draws("Face", "4444aabb"))]);
    assert_eq!((o.bundle, o.installed.len(), o.installed[0].character.as_deref()), (false, 1, Some("Ellen Joe")));
    // one glider made in the look of each of its owners: looks of one thing, not a skin for each
    let o = install(&db, &data, &page("Matching Gliders", 7), &[("Ellen Joe/a.ini", &draws("Wing", "9999aabb")), ("Jane Doe/a.ini", &draws("Wing", "9999aabb"))]);
    assert_eq!((o.bundle, parts_of(&o.installed[0])), (false, on(&[("Ellen Joe", true), ("Jane Doe", false)])));
}

/// What isn't a mod for the loader stays out of Mods, and one line says what it is.
#[test]
fn what_is_no_mod_stays_out_of_mods() {
    let t = Tmp::new("treekinds");
    let mods = t.0.join("Mods");
    let (db, data) = (test_db(&mods), t.0.join("data"));
    let cases: &[(&str, &[(&str, &str)])] = &[
        ("This mod is made for Endfield Framework (EFF)", &[("coat/mod.ini", "[Mod]\nformat=3\nid=coat\ncontrols=ini\n[Constants]\npersist $shape=0\n"), ("coat/state.ini", "[Values]\n$shape=0\n"), ("coat/materials/M_body.effres", "x"), ("coat/textures/body.dds", "x")]),
        ("This mod is made for Better Endfield", &[("coat.bem", "x")]),
        ("This mod is made for Timbre", &[("Coat/overtone.mod.toml", "x"), ("Coat/.overtone/built/main/blend.buf", "x"), ("Coat/Coat.dds", "x")]),
        ("This mod goes into the game's folder, and gachamod doesn't know where that is", &[("Song/Song.zzar", "x"), ("Song/WEM/132106366.wem", "x")]),
        ("This is an add-on for ReShade, a program", &[("Camera.addon64", "x"), ("CameraReShade.ini", "[Diagnostic]\nTrace=0\n")]),
        ("This is a settings file for the game itself (Engine.ini)", &[("Engine.ini", "[/Script/Engine.RendererSettings]\nr.Shadow=1\n")]),
        ("This is a settings file for the game itself (DeviceProfiles.ini)", &[("DeviceProfiles.ini", "[Windows_Highest DeviceProfile]\nCVars=r.Streaming.PoolSize=0\n")]),
        ("It only has files for editing the mod", &[("Coat/Coat.blend", "x"), ("Coat/Body.dds", "x"), ("Coat/hash.json", "x")]),
        ("It only has files for editing the mod", &[("dump/000017-ib=1dc2e4a0-vs=4b25465daccfde2a-ps=863b0d5a66f6b97e.txt", "x"), ("dump/000017-ps-t0=16fe9344-vs=4b25465daccfde2a.dds", "x")]),
        ("This program repairs mods after a game update", &[("fix_all_21.exe", "x")]),
        ("This is a program or script", &[("Patcher/start.py", "x"), ("Patcher/Lib/numpy/mlib.ini", "[meta]\nname=mlib\n"), ("Patcher/Lib/python3.dll", "x")]),
        ("This is a program or script", &[("Plugin/build.ps1", "x"), ("Plugin/config.ini", "[Buttons]\nmap = Y\n"), ("Plugin/src/main.cpp", "x")]),
        ("These files are for the game's own folder", &[("Emu_P.pak", "x"), ("howtomod.txt", "x")]),
        ("Inside is d3dx.ini", &[("d3dx.ini", "[Loader]\n")]),
        ("These textures are for Special K", &[("Angel/Uncompressed_86FC8B79.dds", "x"), ("Angel/20C51FF8.dds", "x")]),
        ("This is a look for XXMI Launcher's own window", &[("Look/Themes/background-image-zzmi.webp", "x"), ("Look/custom-tkinter-theme.json", "{}")]),
        ("Only a text file inside. The mod itself is on mega.nz.", &[("link.txt", "here: https://mega.nz/file/abc#def.\nthanks")]),
        ("Only pictures inside", &[("Icons/one.ico", "x"), ("readme.txt", "x")]),
        ("Only a text file inside", &[("Download here.txt", "x")]),
        ("This is a copy of the mod loader with the author's own shaders in it (030237590a8b4be7-vs_replace.txt), not a mod", &[("Glasses/d3dx.ini", "[Loader]\n"), ("Glasses/d3d11.dll", "x"),
            ("Glasses/ShaderFixes/030237590a8b4be7-vs_replace.txt", "x"), ("Glasses/ShaderFixesDM/hotkeys.ini", "[KeyDepth]\nkey = x\n$d = 1\n")]),
        ("This is a copy of the mod loader itself", &[("MyMI/d3dx.ini", "[Loader]\n"), ("MyMI/d3d11.dll", "x"), ("MyMI/ShaderFixes/mouse.ini", "[Constants]\n$x = 1\n"), ("MyMI/Core/Core.ini", "[Constants]\n$x = 1\n"),
            ("MyMI/Devs/References.ini", "[TextureOverrideA]\nhash = 11112222\nthis = null\n"), ("MyMI/Mods/BufferValues/HealthBar.ini", "[Constants]\n$x = 1\n")]),
    ];
    for (line, files) in cases {
        assert!(!holds_a_mod("zzz", &staged(&data, files)), "{line}");
        let o = install(&db, &data, &page("Some Page", 8), files);
        assert!(o.installed.is_empty() && o.elsewhere.as_deref().is_some_and(|l| l.starts_with(line)), "{line}: {:?}", o.elsewhere);
        assert_eq!(o.notes.last(), o.elsewhere.as_ref());
        assert!(fs::read_dir(&mods).unwrap().next().is_none(), "nothing lands in Mods: {line}");
    }
}

/// The author's own copy of the loader stays out, and the mod beside it goes in. A d3dx.ini packed with a mod starts off:
/// the loader would read it like any other ini.
#[test]
fn an_authors_loader_stays_out() {
    let t = Tmp::new("treeloader");
    let mods = t.0.join("Mods");
    let (db, data) = (test_db(&mods), t.0.join("data"));
    let ini = draws("Kid", "0011aabb");
    let o = install(&db, &data, &page("Kid", 9), &[
        ("OtherMI/d3dx.ini", "[Loader]\n"), ("OtherMI/d3d11.dll", "x"), ("OtherMI/Loader.exe", "x"), ("OtherMI/ShaderFixes/help.ini", "[Constants]\n$x = 1\n"),
        ("OtherMI/Mods/readme.txt", "x"), ("OtherMI/Mods/BufferValues/HealthBar.ini", "namespace = global\\HealthBar\n[Constants]\n$x = 1\n"), ("Kid/Kid.ini", &ini)]);
    let dir = Path::new(&o.installed[0].path);
    assert!(o.installed.len() == 1 && dir.join("Kid.ini").is_file() && !t.0.join("ShaderFixes").exists() && !mods.join("BufferValues").exists());
    assert_eq!(o.notes, ["Left out the mod loader that came with it. You already have one"]);
    // shaders the author added to that loader are named, not the one every copy of GIMI has
    let o = install(&db, &data, &page("Kid", 11), &[
        ("OtherMI/d3dx.ini", "[Loader]\n"), ("OtherMI/nvapi64.dll", "x"), ("OtherMI/ShaderFixes/653c63ba4a73ca8b-vs_replace.txt", "x"), ("OtherMI/ShaderFixes/3c04b4aff4765a16-ps.txt", "x"),
        ("OtherMI/Mods/Kid/Kid.ini", &ini)]);
    assert_eq!((o.installed.len(), o.notes), (1, vec!["Left out the mod loader that came with it, and the shaders the author added to it: 3c04b4aff4765a16-ps.txt. You already have a loader".to_string()]));

    let o = install(&db, &data, &page("Skirt", 10), &[("Skirt/Skirt.ini", &draws("Skirt", "2222aabb")), ("Skirt/d3dx.ini", "[Loader]\n")]);
    let dir = Path::new(&o.installed[0].path);
    assert!(dir.join("DISABLED_d3dx.ini").is_file() && dir.join("Skirt.ini").is_file());
    assert_eq!(o.notes, ["Turned off d3dx.ini inside. That file belongs to the mod loader, which already has one"]);
}

/// Textures for a mod: over the file in the folder of the same name, a question when they are looks of the same file, and
/// the mod's name when it isn't there yet.
#[test]
fn textures_go_into_the_mod_they_are_for() {
    let t = Tmp::new("treetex");
    let data = t.0.join("data");
    let (db, mods) = loader_db(&t.0);
    let ini = "[TextureOverrideIcon]\nhash = 11112222\nthis = ResourceIcon\n[ResourceIcon]\nfilename = Big/Lauren.dds\n";
    let m = install(&db, &data, &page("Icons", 20), &[("Icons/a.ini", ini), ("Icons/Big/Lauren.dds", "big"), ("Icons/Small/Lauren.dds", "small"), ("Icons/Eyes t=52c18227.dds", "blue")]).installed.remove(0);
    let read = |rel: &str| fs::read_to_string(Path::new(&m.path).join(rel)).unwrap();

    // the page of another mod that names this one as needed
    let add = InstallMeta { needs: vec![NeededMod { id: 20, name: "Icons".into(), ..Default::default() }], ..page("Colorful Icons", 21) };
    let o = install(&db, &data, &add, &[("Colorful/Big/Lauren.dds", "big2"), ("Colorful/Small/Lauren.dds", "small2")]);
    assert_eq!((read("Big/Lauren.dds"), read("Small/Lauren.dds")), ("big2".into(), "small2".into()));
    assert_eq!(o.notes, ["Replaced 2 files in Icons. Undo it in the mod's details"]);

    // three eye colors on the mod's own page: the player picks one
    let s = staged(&data, &[("Eyes/Green/Eyes t=52c18227.dds", "green"), ("Eyes/Red/Eyes t=52c18227.dds", "red"), ("Eyes/Red/preview.png", "x")]);
    let o = place(&db, &data, "zzz", &s, &page("More Eyes", 20), &[]).unwrap();
    let c = o.needs_choice.unwrap();
    assert!(o.looks && c.iter().map(|c| c.label.as_str()).collect::<Vec<_>>() == ["Green", "Red"], "{c:?}");
    assert!(c[1].preview.is_some());
    let o = place(&db, &data, "zzz", &s, &page("More Eyes", 20), &[c[1].key.clone()]).unwrap();
    assert_eq!((read("Eyes t=52c18227.dds").as_str(), o.replaced_in.unwrap().id, s.exists()), ("red", m.id.clone(), false));

    // the mod they are for isn't here: nothing lands in Mods, and the button leads to it
    let before = fs::read_dir(&mods).unwrap().count();
    let add = InstallMeta { needs: vec![NeededMod { id: 30, name: "Some Coat".into(), ..Default::default() }], ..page("Coat in Red", 31) };
    let o = install(&db, &data, &add, &[("CoatBodyDiffuse.dds", "x")]);
    assert_eq!(o.elsewhere.as_deref(), Some("These files go into Some Coat, a mod you don't have. Once that one is in, this follows by itself"));
    assert_eq!(o.next, Some(NextStep::GetMod { id: 30, name: "Some Coat".into() }));
    assert_eq!(fs::read_dir(&mods).unwrap().count(), before);
    assert_eq!(backups_of(&db, &m.id).len(), 2);

    // a page that names no mod: the only one with such a file is asked about, never taken by itself
    let s = staged(&data, &[("Dark/Lauren.dds", "dark"), ("Dark/Eyes t=52c18227.dds", "dark"), ("Light/Lauren.dds", "light"), ("Light/Eyes t=52c18227.dds", "light")]);
    let o = place(&db, &data, "zzz", &s, &page("Tan", 32), &[]).unwrap();
    let c = o.needs_choice.unwrap();
    assert_eq!((o.home, c.iter().map(|c| c.label.as_str()).collect::<Vec<_>>()), (true, vec!["Icons"]), "a texture is no mod, so that is no answer");
    // then which look of it
    let o = place(&db, &data, "zzz", &s, &page("Tan", 32), &[c[0].key.clone()]).unwrap();
    let c = o.needs_choice.unwrap();
    assert!(o.looks && !o.home && c.len() == 2 && read("Eyes t=52c18227.dds") == "red", "{c:?}");
    let o = place(&db, &data, "zzz", &s, &page("Tan", 32), &[c[1].key.clone()]).unwrap();
    assert_eq!((o.replaced_in.map(|m| m.id), read("Eyes t=52c18227.dds").as_str()), (Some(m.id.clone()), "light"));
}

/// Real pages of Genshin Impact, a folder for each with the main file's id lower than the other one's: that one waits for the main
/// file and then goes into it.
#[test]
#[ignore = "needs downloads: GACHAMOD_REAL_PAGES=<folder>"]
fn real_pages_with_a_file_beside_the_main_one() {
    let t = Tmp::new("treereal");
    let mods = t.0.join("Mods");
    let (db, data) = (test_db(&mods), t.0.join("data"));
    crate::games::save_paths(&db.lock().unwrap(), "gi", &crate::games::GamePaths { mods_dir: Some(mods.to_string_lossy().into_owned()), ..Default::default() }).unwrap();
    for p in entries(Path::new(&std::env::var_os("GACHAMOD_REAL_PAGES").expect("the folder"))) {
        let (files, meta) = (entries(&p), InstallMeta { others: true, ..page("Real", name_of(&p).parse().unwrap()) });
        let put = |f: &Path| { let s = stage_any(&data, f).unwrap(); (over_its_main(&db, "gi", &s, &meta), place_all(&db, &data, "gi", &s, &meta).unwrap()) };
        let beside = stage_any(&data, &files[1]).unwrap();
        assert!(over_its_main(&db, "gi", &beside, &meta), "{p:?}");
        let (first, main) = put(&files[0]);
        assert!(!first && main.installed.len() == 1, "{main:?}");
        let (again, o) = put(&files[1]);
        println!("{p:?}: {:?} {:?}", o.notes, o.needs_choice.as_ref().map(Vec::len));
        assert!(!again && o.installed.is_empty() && o.replaced_in.is_some_and(|m| m.id == main.installed[0].id));
    }
}

/// A repair of the same page that draws by itself (the hair's textures) can't go into the mod: it stands beside it as its sub-mod, on
/// together, without a conflict over the parts both name. Two mods that don't belong together still have one.
#[test]
fn a_repair_that_draws_by_itself_stands_beside_its_mod() {
    let t = Tmp::new("treefix");
    let (db, data) = (test_db(&t.0.join("Mods")), t.0.join("data"));
    let coat = |hash: &str| [("Coat/coat.ini", draws("Coat", hash)), ("Coat/Coat.ib", "x".into())];
    let glow = "[TextureOverrideHair]\nhash = 53cdac6c\nrun = CommandListSkinTexture\nmatch_priority = 0\n[TextureOverride1]\nhash = 5f107420\nthis = Resource1\n[Resource1]\nfilename = 1.dds\n";
    let put = |meta: &InstallMeta, files: &[(&str, &str)]| {
        let m = install(&db, &data, meta, files).installed.remove(0);
        crate::library::set_enabled(&db.lock().unwrap(), "zzz", std::slice::from_ref(&m.id), true).unwrap();
        m.id
    };
    let c = coat("53cdac6c");
    let main = put(&page("Coat", 71), &c.each_ref().map(|(p, s): &(&str, String)| (*p, s.as_str())));
    let fix = [("glow/1.ini", glow), ("glow/1.dds", "x")];
    let id = put(&InstallMeta { goes_with: Some(main.clone()), ..page("Coat (fix)", 71) }, &fix);
    let rows = || crate::library::list(&db.lock().unwrap(), "zzz").unwrap();
    let of = |id: &str| { let m = rows().into_iter().find(|m| m.id == id).unwrap(); (m.name.clone(), m.enabled, m.conflicts, m.parent) };
    assert_eq!(of(&main), ("Coat".into(), true, 0, None));
    assert_eq!(of(&id), ("Coat (fix)".into(), true, 0, Some(main.clone())));
    assert!(crate::ini::conflicts(&db.lock().unwrap(), "zzz").unwrap().is_empty());
    // unlinked by the player they are two mods that change the same parts
    let link = |parent: &str| crate::library::update_meta(&db.lock().unwrap(), "zzz", &id, &crate::library::MetaPatch { parent: Some(parent.into()), ..Default::default() }).unwrap().conflicts;
    assert_eq!((link(""), of(&main).2), (1, 1));
    assert_eq!((link(&main), of(&main).2), (0, 0));
    // the same files from another page say it
    let other = put(&page("Hair", 72), &fix);
    assert_eq!((of(&other).2, of(&other).3), (2, None));
    // one whose mod is gone meanwhile is a mod like any other
    assert_eq!(of(&put(&InstallMeta { goes_with: Some("gone".into()), ..page("Late", 73) }, &[("a.ini", "[TextureOverrideA]\nhash = 0a0b0c0d\nhandling = skip\n")])).3, None);
}

/// A file from anywhere, dropped on the wrong game: nothing goes in, and the button installs it in its own.
#[test]
fn a_mod_for_another_game() {
    let t = Tmp::new("treeother");
    let mods = t.0.join("Mods");
    let (db, data) = (test_db(&mods), t.0.join("data"));
    let of = |g: &str, n: usize| crate::live::who::table(g).looks.iter().flat_map(|l| l.hashes.first()).take(n).enumerate().map(|(i, h)| format!("[TextureOverrideA{i}]\nhash = {h}\nhandling = skip\n")).collect::<String>();
    let dropped = InstallMeta { name: Some("Coat".into()), ..Default::default() };
    let o = install(&db, &data, &dropped, &[("Coat/a.ini", &of("gi", 3))]);
    assert_eq!((o.elsewhere.as_deref(), o.next), (Some("This mod is for Genshin Impact, so it does nothing in Zenless Zone Zero"), Some(NextStep::OtherGame { game: "gi".into() })));
    assert!(fs::read_dir(&mods).unwrap().next().is_none());
    // too few to tell, one that has both games, and one from a page of this game go in
    for (meta, ini) in [(&dropped, of("gi", 2)), (&dropped, of("gi", 3) + &of("zzz", 1)), (&page("Coat", 5), of("gi", 3))] { assert_eq!(install(&db, &data, meta, &[("Coat/a.ini", &ini)]).installed.len(), 1); }
}

/// An update with only a new ini goes into the mod it updates, whatever its name, and the old ini makes room. Undo brings it
/// back. Without the mod it waits, and says which file or mod to install first.
#[test]
fn an_ini_on_its_own_goes_into_its_mod() {
    let t = Tmp::new("treeaddon");
    let mods = t.0.join("Mods");
    let (db, data) = (test_db(&mods), t.0.join("data"));
    let ini = |hash: &str| format!("[TextureOverrideCoat]\nhash = {hash}\nvb0 = ResourceCoatPosition\nib = ResourceCoatIB\nps-t0 = ResourceCoatDiffuse\n[ResourceCoatPosition]\nfilename = .\\Coat\\CoatPosition.buf\n[ResourceCoatIB]\nfilename = .\\Coat\\Coat.ib\n[ResourceCoatDiffuse]\nfilename = .\\Coat\\CoatDiffuse.dds\n[ResourceLeftover]\nfilename = gone.buf\n");
    let (old, new) = (ini("0011aabb"), ini("2222aabb"));
    let update = InstallMeta { others: true, ..page("Coat", 50) };

    // before the mod is here: the main file goes first
    let s = staged(&data, &[("coat 4.6 fix/merged.ini", &new)]);
    assert_eq!(holds(&db, "zzz", &s, &update), Holds::AddOn);
    let o = place(&db, &data, "zzz", &s, &update, &[]).unwrap();
    assert!(o.installed.is_empty() && o.elsewhere.as_deref().is_some_and(|l| l.contains("main file is in")), "{:?}", o.elsewhere);
    // for a mod of another page, it names that one
    let edit = InstallMeta { needs: vec![NeededMod { id: 50, name: "Coat".into(), required: true }], ..page("Longer Coat", 51) };
    let o = install(&db, &data, &edit, &[("merged.ini", &new)]);
    assert_eq!(o.next, Some(NextStep::GetMod { id: 50, name: "Coat".into() }));
    // with that mod here in a version that has other files, it says so instead of asking for it again
    let other = install(&db, &data, &page("Coat", 50), &[("Coat 2/a.ini", &draws("Coat2", "5555aabb")), ("Coat 2/Coat2.ib", "x")]).installed.remove(0);
    let o = install(&db, &data, &edit, &[("merged.ini", &new)]);
    assert!(o.elsewhere.as_deref().is_some_and(|l| l.starts_with("This goes with Coat, but your copy")), "{:?}", o.elsewhere);
    // the same on its own page, where an update leaves the copy that is here alone
    for replaces in [None, Some(other.id.clone())] {
        let o = install(&db, &data, &InstallMeta { replaces, ..update.clone() }, &[("merged.ini", &new)]);
        assert!(o.installed.is_empty() && o.elsewhere.as_deref().is_some_and(|l| l.starts_with("This goes with Coat, but your copy")), "{:?}", o.elsewhere);
    }
    assert!(Path::new(&other.path).join("a.ini").is_file());
    crate::library::remove(&db.lock().unwrap(), &data, "zzz", &[other.id], "test").unwrap();
    // the only file of a page that names nothing goes in as the author made it
    assert_eq!(install(&db, &data, &page("Odd one", 52), &[("a.ini", &new)]).installed.len(), 1);

    let files = [("Coat Mod/coat.ini", old.as_str()), ("Coat Mod/Coat/CoatPosition.buf", "x"), ("Coat Mod/Coat/Coat.ib", "x"), ("Coat Mod/Coat/CoatDiffuse.dds", "x")];
    let m = install(&db, &data, &page("Coat", 50), &files).installed.remove(0);
    let dir = Path::new(&m.path);
    let mut update = InstallMeta { replaces: Some(m.id.clone()), ..update };
    update.source.as_mut().unwrap().remote_updated = Some(900);
    let o = install(&db, &data, &update, &[("coat 4.6 fix/merged.ini", &new), ("coat 4.6 fix/readme.txt", "x")]);
    assert_eq!(o.notes, ["Put merged.ini into Coat, over the old one. Undo it in the mod's details", "Turned off coat.ini, which the new one replaces"]);
    let got = o.replaced_in.unwrap();
    assert_eq!((&got.id, got.ini_count, got.source.unwrap().remote_updated), (&m.id, 1, Some(900)));
    assert!(dir.join("merged.ini").is_file() && dir.join("DISABLED_coat.ini").is_file() && dir.join("Coat/Coat.ib").is_file());
    let b = backups_of(&db, &m.id).remove(0);
    crate::backups::restore(&db.lock().unwrap(), &b.id).unwrap();
    assert!(dir.join("coat.ini").is_file() && !dir.join("merged.ini").exists() && !dir.join("DISABLED_coat.ini").exists());

    // the same name replaces the ini itself
    let o = install(&db, &data, &update, &[("coat.ini", &new)]);
    assert_eq!(o.notes, ["Put coat.ini into Coat, over the old one. Undo it in the mod's details"]);
    assert!(fs::read_to_string(dir.join("coat.ini")).unwrap().contains("2222aabb"));
}

/// A merged mod that ships fewer variants than its ini names is whole: every kind of mesh is there. So is one with a slip in
/// a texture line, and one that writes with the loader's own font.
#[test]
fn a_merged_mod_with_few_of_its_variants_is_whole() {
    let t = Tmp::new("treefew");
    let (db, data) = (test_db(&t.0.join("Mods")), t.0.join("data"));
    let mut ini = String::from("[TextureOverrideCoat]\nhash = 0011aabb\nrun = CommandListCoat\n[CommandListCoat]\n");
    for i in 0..40 { ini.push_str(&format!("if $swapvar == {i}\nvb0 = ResourcePosition.{i}\nib = ResourceIB.{i}\nendif\n")); }
    for i in 0..40 { ini.push_str(&format!("[ResourcePosition.{i}]\nfilename = .\\Coat{i:03}\\CoatPosition.buf\n[ResourceIB.{i}]\nfilename = .\\Coat{i:03}\\Coat.ib\n")); }
    let files = [("Coat/merged.ini", ini.as_str()), ("Coat/Coat001/CoatPosition.buf", "x"), ("Coat/Coat001/Coat.ib", "x"), ("Coat/Coat007/CoatPosition.buf", "x"), ("Coat/Coat007/Coat.ib", "x")];
    let meta = InstallMeta { others: true, ..page("Coat", 80) };
    assert_eq!(holds(&db, "zzz", &staged(&data, &files), &meta), Holds::Mod);
    assert_eq!(install(&db, &data, &meta, &files).installed.len(), 1);
    let ini = "[TextureOverrideSign]\nhash = 0022aabb\nthis = ResourceSign\n[TextureOverrideSign2]\nhash = 0033aabb\nthis = ResourceSign2\n[ResourceSign]\nfilename = sign.dds\n[ResourceSign2]\nfilename = .dds\n";
    assert_eq!(install(&db, &data, &InstallMeta { others: true, ..page("Sign", 81) }, &[("a.ini", ini), ("sign.dds", "x")]).installed.len(), 1);
    let ini = "[TextureOverrideText]\nhash = 0044aabb\nps-t0 = ResourceFont\n[ResourceFont]\nfilename = ShaderFixes/Font.dds\n";
    assert_eq!(install(&db, &data, &InstallMeta { others: true, ..page("Text", 82) }, &[("a.ini", ini)]).installed.len(), 1);
}

/// A picture pack whose ini has more slots than it ships goes in on its own. When a mod of its page has the rest, it goes
/// over that one: an update with only what's new. A page that names the mod it needs gets that one first.
#[test]
fn a_pack_with_empty_slots_goes_in_or_over_its_mod() {
    let t = Tmp::new("treeslots");
    let (db, data) = (test_db(&t.0.join("Mods")), t.0.join("data"));
    let mut ini = String::from("[TextureOverrideLoading]\nhash = 0011aabb\nrun = CommandListSlots\n[CommandListSlots]\n");
    for i in 0..10 { ini.push_str(&format!("if $slot == {i}\nthis = ResourceSlot{i}\nendif\n")); }
    for i in 0..10 { ini.push_str(&format!("[ResourceSlot{i}]\nfilename = dds/{i}.dds\n")); }
    let names: Vec<String> = (0..10).map(|i| format!("Screens/dds/{i}.dds")).collect();
    let pack = |of: std::ops::Range<usize>| -> Vec<(&str, &str)> { std::iter::once(("Screens/Code.ini", ini.as_str())).chain(names[of].iter().map(|n| (n.as_str(), "x"))).collect() };
    let of_page = |id: u64| InstallMeta { others: true, ..page("Screens", id) };
    assert_eq!(holds(&db, "zzz", &staged(&data, &pack(8..10)), &of_page(90)), Holds::Mod);
    assert_eq!(install(&db, &data, &of_page(90), &pack(8..10)).installed.len(), 1);

    let m = install(&db, &data, &of_page(91), &pack(0..8)).installed.remove(0);
    let o = install(&db, &data, &of_page(91), &pack(8..10));
    assert_eq!(o.replaced_in.map(|m| m.id), Some(m.id));
    assert!((0..10).all(|i| Path::new(&m.path).join(format!("dds/{i}.dds")).is_file()));

    let needs = InstallMeta { needs: vec![NeededMod { id: 93, name: "Base".into(), required: false }], ..of_page(92) };
    assert_eq!(install(&db, &data, &needs, &pack(8..10)).next, Some(NextStep::GetMod { id: 93, name: "Base".into() }));
}

/// A mod that needs another one goes in and says what is missing.
#[test]
fn a_needed_mod_is_named() {
    let t = Tmp::new("treeneeds");
    let (db, data) = (test_db(&t.0.join("Mods")), t.0.join("data"));
    let ini = "[TextureOverrideFace]\nhash = 0011aabb\nthis = ResourceFace\n[ResourceFace]\nfilename = f.dds\n";
    let meta = InstallMeta { needs: vec![NeededMod { id: 60, name: "Icon Fix".into(), required: true }], ..page("Icons", 61) };
    let o = install(&db, &data, &meta, &[("a.ini", ini), ("f.dds", "x")]);
    let said = (1, vec!["The mod also needs Icon Fix, which you don't have".to_string()], Some(NextStep::GetMod { id: 60, name: "Icon Fix".into() }));
    assert_eq!((o.installed.len(), o.notes, o.next), said);
    // the same for a mod in several parts, which go in without asking
    let two = staged(&data, &[("One/a.ini", ini), ("One/f.dds", "x"), ("Two/b.ini", &draws("Two", "5555aabb")), ("Two/Two.ib", "x")]);
    let o = place_all(&db, &data, "zzz", &two, &InstallMeta { source: page("Two", 62).source, ..meta.clone() }).unwrap();
    assert_eq!((o.installed.len(), o.notes, o.next), said);
    // under any name it came with, it counts as there
    install(&db, &data, &InstallMeta { name: Some("Somebody's IconFix v2".into()), ..Default::default() }, &[("b.ini", "[TextureOverrideB]\nhash = 7777aabb\nthis = ResourceB\n")]);
    assert_eq!(install(&db, &data, &meta, &[("a.ini", ini), ("f.dds", "x")]).next, None);
}

/// An outfit with its face in a folder of its own, as two authors' would look on disk: only `sakura` has the files that the
/// fix's ini draws with.
fn outfits(db: &crate::db::Shared, data: &Path) -> (ModEntry, ModEntry) {
    let face = "[TextureOverrideFaceBlend]\nhash = 0011aabb\nvb0 = ResourceFacePosition\n[TextureOverrideFaceIB]\nhash = 0022aabb\nib = ResourceFaceAIB\nps-t0 = ResourceF\ndrawindexed = 300, 0, 0\n[ResourceFacePosition]\nfilename = 0FacePosition.buf\n[ResourceFaceAIB]\nfilename = 0FaceA.ib\n[ResourceF]\nfilename = f.dds\n";
    let one = |name: &str, id: u64, files: &[(&str, &str)]| {
        let meta = InstallMeta { character: Some("Ellen Joe".into()), ..page(name, id) };
        install(db, data, &meta, files).installed.remove(0)
    };
    let sakura = one("Ellen Sakura Dress v1.1(2.5fix)", 90, &[("Sakura/Body.ini", &draws("Body", "3333aabb")), ("Sakura/Body.ib", "x"), ("Sakura/face/0Face.ini", face),
        ("Sakura/face/0FaceA.ib", "ib"), ("Sakura/face/0FacePosition.buf", "old"), ("Sakura/face/f.dds", "f")]);
    let other = one("Ellen Office", 91, &[("Office/Body.ini", &draws("Body", "3333aabb")), ("Office/Body.ib", "x"), ("Office/OfficeFace.ini", &draws("OfficeFace", "0022aabb")), ("Office/OfficeFace.ib", "x")]);
    (sakura, other)
}

/// A new face for `sakura`: the ini, new meshes and shaders, but neither the index buffer nor the texture it draws with.
const FACE_FIX: &[(&str, &str)] = &[("face/0Face.ini", "; blinking eyes\n[TextureOverrideFaceBlend]\nhash = 0011aabb\nvb0 = ResourceFacePosition\nvb1 = ResourceMouth\nvb2 = ResourceEyes\n[TextureOverrideFaceIB]\nhash = 0022aabb\nib = ResourceFaceAIB\nps-t0 = ResourceF\ndrawindexed = 300, 0, 0\n[ResourceFacePosition]\nfilename = 0FacePosition.buf\n[ResourceMouth]\nfilename = 0Mouth.buf\n[ResourceEyes]\nfilename = 0Eyes.buf\n[ResourceFaceAIB]\nfilename = 0FaceA.ib\n[ResourceF]\nfilename = f.dds\n"),
    ("face/0FacePosition.buf", "new"), ("face/0Mouth.buf", "m"), ("face/0Eyes.buf", "e"), ("face/0Blink.hlsl", "h"), ("preview.jpg", "p")];

fn fix_page(says: &str) -> InstallMeta { InstallMeta { character: Some("Ellen Joe".into()), says: says.into(), ..page("Ellen 3.2 face fix + blink", 92) } }

fn put_now(db: &crate::db::Shared, data: &Path, meta: &InstallMeta, files: &[(&str, &str)], choose: &[String]) -> InstallOutcome {
    place(db, data, "zzz", &staged(data, files), meta, choose).unwrap()
}

/// Every file of a mod with its text, without gachamod's own.
fn texts_of(m: &ModEntry) -> Vec<(String, String)> {
    let dir = Path::new(&m.path);
    let mut v: Vec<_> = all_files(dir).iter().filter(|f| !name_of(f).starts_with(".gachamod")).map(|f| (rel_key(dir, f), fs::read_to_string(f).unwrap())).collect();
    v.sort();
    v
}

/// A fix with a page of its own goes into the folder of the mod its page names, over the files there, and Undo gives every
/// byte back. It's no skin of its own, and the mod stays off or on.
#[test]
fn a_fix_goes_into_the_mod_its_page_names() {
    let t = Tmp::new("treefix");
    let mods = t.0.join("Mods");
    let (db, data) = (test_db(&mods), t.0.join("data"));
    let (sakura, other) = outfits(&db, &data);
    let before = texts_of(&sakura);
    let says = "Copy the face folder and overwrite the one in the root of Ellen Sakura Dress v1.1 (2.5fix)";
    // two of the mods here are named: a question
    assert!(put_now(&db, &data, &fix_page(&format!("{says}. Not for Ellen Office mods")), FACE_FIX, &[]).home);
    let o = put_now(&db, &data, &fix_page(says), FACE_FIX, &[]);
    assert!(o.installed.is_empty() && o.needs_choice.is_none());
    assert_eq!(o.replaced_in.as_ref().map(|m| (&m.id, m.enabled)), Some((&sakura.id, sakura.enabled)));
    assert_eq!(o.notes, ["Ellen 3.2 face fix + blink went into Ellen Sakura Dress v1.1(2.5fix). Undo it in the mod's details"]);
    let now = texts_of(&sakura);
    let text = |f: &str| now.iter().find(|(r, _)| r == f).map(|(_, t)| t.as_str());
    assert_eq!((text("face/0FacePosition.buf"), text("face/0Mouth.buf"), text("face/0FaceA.ib")), (Some("new"), Some("m"), Some("ib")));
    assert!(text("face/0Face.ini").unwrap().contains("blinking eyes"));
    assert_eq!(crate::library::scan(&db, "zzz").unwrap().len(), 2, "no mod of its own");
    crate::backups::restore(&db.lock().unwrap(), o.undo.as_ref().unwrap()).unwrap();
    assert_eq!(texts_of(&sakura), before);
    // a comment in the ini or a readme says it too, for a file from this PC
    let mut local = FACE_FIX.to_vec();
    local.push(("read me.txt", "for Ellen Sakura Dress v1.1"));
    let o = put_now(&db, &data, &InstallMeta { name: Some("face fix".into()), ..Default::default() }, &local, &[]);
    assert_eq!(o.replaced_in.map(|m| m.id), Some(sakura.id));
    assert_eq!(texts_of(&other).len(), 4);
}

/// When nothing says which mod a fix is for, the player is asked and nothing goes into Mods before that. The answer holds for
/// the page's next version, also "As a separate mod".
#[test]
fn a_fix_without_a_name_asks_which_mod_it_is_for() {
    let t = Tmp::new("treeask");
    let (db, data) = (test_db(&t.0.join("Mods")), t.0.join("data"));
    let (sakura, _) = outfits(&db, &data);
    let count = || crate::library::scan(&db, "zzz").unwrap().len();
    let meta = fix_page("My first mod, enjoy");
    let s = staged(&data, FACE_FIX);
    let o = place(&db, &data, "zzz", &s, &meta, &[]).unwrap();
    let asked: Vec<(String, String)> = o.needs_choice.unwrap().into_iter().map(|c| (c.key, c.label)).collect();
    assert_eq!(asked, [(format!("home:{}", sakura.id), sakura.name.clone()), ("home:own".to_string(), "As a separate mod".to_string())]);
    assert!(o.home && !o.looks && o.installed.is_empty() && count() == 2);
    let o = place(&db, &data, "zzz", &s, &meta, &[asked[0].0.clone()]).unwrap();
    assert_eq!(o.replaced_in.map(|m| m.id), Some(sakura.id.clone()));
    // the next version goes the same way
    let o = put_now(&db, &data, &meta, FACE_FIX, &[]);
    assert_eq!((o.needs_choice.is_none(), o.replaced_in.map(|m| m.id)), (true, Some(sakura.id)));
    // another page, on its own
    let meta = InstallMeta { source: page("x", 93).source, ..meta };
    let o = put_now(&db, &data, &meta, FACE_FIX, &["home:own".into()]);
    assert_eq!((o.installed.len(), count()), (1, 3));
    assert!(put_now(&db, &data, &InstallMeta { name: Some("Ellen blink 2".into()), ..meta }, FACE_FIX, &[]).needs_choice.is_none());
}

/// Another program has one of the mod's files open: the old ini, which would draw over the new one if it stayed on, or one that the
/// fix brings anew. The fix stays out then, every file is as it was, and no backup says anything else.
#[cfg(windows)]
#[test]
fn a_fix_stays_out_while_a_file_is_in_use() {
    use std::os::windows::fs::OpenOptionsExt;
    let t = Tmp::new("treeheld");
    let (db, data) = (test_db(&t.0.join("Mods")), t.0.join("data"));
    let (sakura, _) = outfits(&db, &data);
    let face = Path::new(&sakura.path).join("face");
    // an ini the author turned off keeps its name
    fs::write(face.join("DISABLED_0Face.ini"), "off").unwrap();
    let (before, backups) = (texts_of(&sakura), backups_of(&db, &sakura.id).len());
    // under another name, so the old one has to make room
    let new = FACE_FIX.iter().map(|(f, x)| (f.replace("0Face.ini", "NewFace.ini"), *x)).collect::<Vec<_>>();
    let new: Vec<(&str, &str)> = new.iter().map(|(f, x)| (f.as_str(), *x)).collect();
    let meta = fix_page("For Ellen Sakura Dress v1.1 (2.5fix)");
    let s = staged(&data, &new);
    for (file, says) in [("0Face.ini", "Windows wouldn't let gachamod change"), ("0FacePosition.buf", "")] {
        let held = fs::OpenOptions::new().read(true).share_mode(1).open(face.join(file)).unwrap();
        let e = place(&db, &data, "zzz", &s, &meta, &[]).unwrap_err().to_string();
        assert!(e.contains(says), "{e}");
        drop(held);
        assert_eq!((texts_of(&sakura), backups_of(&db, &sakura.id).len()), (before.clone(), backups), "{file}");
    }
    let o = put_now(&db, &data, &meta, &new, &[]);
    assert_eq!(o.notes.get(1).map(String::as_str), Some("Turned off 0Face.ini, which the new one replaces"));
    let now: Vec<String> = texts_of(&sakura).into_iter().map(|(f, _)| f).filter(|f| f.ends_with(".ini") && f.starts_with("face/")).collect();
    assert_eq!(now, ["face/DISABLED2_0Face.ini", "face/DISABLED_0Face.ini", "face/NewFace.ini"]);
    assert_eq!(fs::read_to_string(face.join("DISABLED_0Face.ini")).unwrap(), "off");
}

/// Two mods the page links, one that has only most of the files, or nothing but the same author: a question, never a guess. And
/// a page with a bigger file has its own mod, which is missing here.
#[test]
fn a_fix_asks_when_it_could_be_for_another_mod() {
    let t = Tmp::new("treetwo");
    let (db, data) = (test_db(&t.0.join("Mods")), t.0.join("data"));
    let (sakura, _) = outfits(&db, &data);
    let files = texts_of(&sakura);
    let by = |m: InstallMeta| InstallMeta { source: m.source.map(|s| crate::model::ModSource { submitter: Some("Someone".into()), ..s }), ..m };
    let copy = |name: &str, id: u64, files: &[(String, String)]| {
        let v: Vec<(&str, &str)> = files.iter().map(|(f, x)| (f.as_str(), x.as_str())).collect();
        install(&db, &data, &by(InstallMeta { character: Some("Ellen Joe".into()), ..page(name, id) }), &v);
    };
    copy("Ellen Night Dress", 97, &files);
    // this one never had the texture
    let day: Vec<(String, String)> = files.iter().filter(|(f, _)| f != "face/f.dds").map(|(f, x)| (f.clone(), x.replace("ps-t0 = ResourceF\n", ""))).collect();
    copy("Ellen Day Dress", 98, &day);
    let asks = |meta: &InstallMeta, files: &[(&str, &str)]| {
        let o = put_now(&db, &data, meta, files, &[]);
        assert!(o.home && o.installed.is_empty() && o.replaced_in.is_none(), "{o:?}");
        let mut names: Vec<String> = o.needs_choice.unwrap().into_iter().map(|c| c.label).collect();
        assert_eq!(names.pop().as_deref(), Some("As a separate mod"));
        names
    };
    let needs = |ids: &[u64]| InstallMeta { needs: ids.iter().map(|&id| NeededMod { id, name: "x".into(), required: false }).collect(), ..fix_page("Enjoy") };
    let mut both = asks(&needs(&[90, 97]), FACE_FIX);
    both.sort();
    assert_eq!(both, ["Ellen Night Dress", "Ellen Sakura Dress v1.1(2.5fix)"]);
    // an ini on its own that draws with three files, of which this one has two
    let ini = [("face/0Face.ini", "[TextureOverrideFaceIB]\nhash = 0022aabb\nvb0 = ResourceP\nib = ResourceA\nps-t0 = ResourceF\ndrawindexed = auto\n[ResourceP]\nfilename = 0FacePosition.buf\n[ResourceA]\nfilename = 0FaceA.ib\n[ResourceF]\nfilename = f.dds\n")];
    assert_eq!(asks(&needs(&[98]), &ini), ["Ellen Day Dress"]);
    assert_eq!(asks(&by(fix_page("Enjoy")), FACE_FIX).first().map(String::as_str), Some("Ellen Night Dress"));
    // unless the file is called like one of the page's links
    let file = |ids: &[u64], file: &str| { let m = InstallMeta { others: true, ..needs(ids) }; InstallMeta { source: m.source.map(|s| crate::model::ModSource { file_name: Some(file.into()), ..s }), ..m } };
    let o = put_now(&db, &data, &file(&[90, 97], "toggles.zip"), &ini, &[]);
    assert!(!o.home && o.replaced_in.is_none() && o.elsewhere.as_deref().is_some_and(|l| l.contains("main file is in")), "{o:?}");
    assert_eq!(asks(&file(&[90, 97], "ellen_night_dress_ini_4724c.zip"), &ini), ["Ellen Night Dress", "Ellen Sakura Dress v1.1(2.5fix)"]);
    // one link: that one, though another has all of the files too
    let o = put_now(&db, &data, &file(&[97], "ellen_night_dress_ini_4724c.zip"), &ini, &[]);
    assert_eq!(o.replaced_in.map(|m| m.name).as_deref(), Some("Ellen Night Dress"));
}

/// A file that the fix looks for and no mod of the character has says nothing about the mod that is meant: its author forgot it.
/// One that another mod has does: then the named mod has only most of them.
#[test]
fn a_file_nobody_has_says_nothing() {
    let t = Tmp::new("treeslip");
    let (db, data) = (test_db(&t.0.join("Mods")), t.0.join("data"));
    let uses = |n: usize, file: &str| format!("[TextureOverride{n}]\nhash = 444{n}aabb\nthis = Resource{n}\n[Resource{n}]\nfilename = {file}\n");
    let ini = draws("Body", "3333aabb") + &uses(1, "Hair.dds") + &uses(2, "Coat.dds");
    let one = |name: &str, id: u64, files: &[&str]| {
        let all: Vec<(&str, &str)> = std::iter::once(("Body.ini", ini.as_str())).chain(files.iter().map(|f| (*f, "x"))).collect();
        install(&db, &data, &InstallMeta { character: Some("Ellen Joe".into()), ..page(name, id) }, &all).installed.remove(0)
    };
    let kimono = one("Ellen Kimono Dress", 90, &["Body.ib", "Hair.dds", "Coat.dds"]);
    one("Ellen Office Suit", 91, &["Body.ib", "Hair.dds"]);
    let fix = ini.clone() + &uses(3, "Shine.dds");
    let put = || put_now(&db, &data, &InstallMeta { needs: vec![NeededMod { id: 90, name: "Ellen Kimono Dress".into(), required: false }], ..fix_page("Enjoy") }, &[("Body.ini", &fix)], &[]);
    assert_eq!(put().replaced_in.map(|m| m.id), Some(kimono.id));
    one("Ellen Summer Dress", 95, &["Body.ib", "Hair.dds", "Shine.dds"]);
    assert!(put().home);
}

/// Mods that take something away lack files on purpose: they go in as they are, without a question. So does an outfit that
/// forgot a texture or two, whatever it links to.
#[test]
fn a_mod_that_hides_something_is_no_fix() {
    let t = Tmp::new("treehide");
    let (db, data) = (test_db(&t.0.join("Mods")), t.0.join("data"));
    outfits(&db, &data);
    let hide = "[TextureOverrideFaceBlend]\nhash = 0011aabb\nvb0 = ResourceFacePosition\n[TextureOverrideFaceIB]\nhash = 0022aabb\nhandling = skip\n[ResourceFacePosition]\nfilename = 0FacePosition.buf\n";
    let gone = "[TextureOverrideFaceIB]\nhash = 0022aabb\nhandling = skip\nvb0 = ResourceP\nib = ResourceA\nps-t0 = ResourceF\ndrawindexed = auto\n[ResourceP]\nfilename = 0FacePosition.buf\n[ResourceA]\nfilename = 0FaceA.ib\n[ResourceF]\nfilename = f.dds\n";
    let slip = draws("Body", "3333aabb") + "[TextureOverrideHair]\nhash = 4444aabb\nthis = ResourceHair\n[ResourceHair]\nfilename = f.dds\n";
    let linked = InstallMeta { needs: vec![NeededMod { id: 90, name: "Ellen Sakura Dress".into(), required: false }], ..fix_page("Based on Ellen Sakura Dress v1.1") };
    for (n, meta, files) in [
        ("No more Ellen", fix_page("Because I hate her"), vec![("face/0Face.ini", hide)]),
        ("Delete Ellen", fix_page("Invisible"), vec![("face/0Face.ini", gone)]),
        ("Ellen Mashup", linked, vec![("Body.ini", slip.as_str()), ("Body.ib", "x")]),
    ] {
        let o = put_now(&db, &data, &InstallMeta { name: Some(n.into()), source: page(n, 94).source, ..meta }, &files, &[]);
        assert_eq!((o.installed.len(), o.needs_choice.is_none(), o.replaced_in.is_none()), (1, true, true), "{n}");
    }
}

/// New textures that draw by themselves, on a page that says to put them into another mod's folder: always a question, and the
/// answer puts them over the files of the same names there.
#[test]
fn a_retexture_for_another_mod_asks() {
    let t = Tmp::new("treeretex");
    let (db, data) = (test_db(&t.0.join("Mods")), t.0.join("data"));
    let (sakura, _) = outfits(&db, &data);
    let files: &[(&str, &str)] = &[("Oiled/face/f.dds", "oiled"), ("Oiled/face/glow.ini", "[TextureOverrideGlow]\nhash = 7777aabb\nthis = ResourceG\n[ResourceG]\nfilename = f.dds\n"), ("Oiled/how to.txt", "x")];
    let says = "Original mod required: Ellen Sakura Dress v1.1(2.5fix)";
    let meta = InstallMeta { into_other: true, ..fix_page(says) };
    let o = put_now(&db, &data, &meta, files, &[]);
    assert_eq!((o.home, o.needs_choice.map(|c| c.len())), (true, Some(2)));
    let o = put_now(&db, &data, &meta, files, &[format!("home:{}", sakura.id)]);
    assert_eq!(o.replaced_in.map(|m| m.id), Some(sakura.id.clone()));
    let now = texts_of(&sakura);
    assert!(now.contains(&("face/f.dds".into(), "oiled".into())) && now.iter().any(|(f, _)| f == "face/glow.ini"), "{now:?}");
    // the same files on a page that says nothing of the kind are a mod
    let o = put_now(&db, &data, &InstallMeta { into_other: false, source: page("x", 95).source, ..meta }, files, &[]);
    assert_eq!(o.installed.len(), 1);
}

/// A fix that was installed as a mod before this rule is found, with where it belongs, and nothing else is. It moves in as its
/// author made it, its own folder goes to the trash, and an update of the mod says that it took the fix out.
#[test]
fn an_installed_fix_is_offered_its_place() {
    let t = Tmp::new("treeloose");
    let (db, data) = (test_db(&t.0.join("Mods")), t.0.join("data"));
    let (sakura, _) = outfits(&db, &data);
    let fix = put_now(&db, &data, &InstallMeta { needs: vec![], ..fix_page("") }, FACE_FIX, &["home:own".into()]).installed.remove(0);
    let slip = put_now(&db, &data, &InstallMeta { character: Some("Ellen Joe".into()), ..page("Ellen Swim", 96) }, &[("Swim.ini", &(draws("Swim", "8888aabb") + "[TextureOverrideHair]\nhash = 4444aabb\nthis = ResourceHair\n[ResourceHair]\nfilename = f.dds\n")), ("Swim.ib", "x")], &[]);
    assert_eq!(slip.installed.len(), 1);
    let list = || crate::library::list(&db.lock().unwrap(), "zzz").unwrap();
    assert_eq!(loose_fixes(&list()), [LooseFix { mod_id: fix.id.clone(), name: fix.name.clone(), into: sakura.id.clone(), into_name: sakura.name.clone() }]);
    let (before, on, was) = (texts_of(&sakura), sakura.enabled, list().into_iter().find(|m| m.id == fix.id).unwrap());
    let o = move_in(&db, &data, "zzz", &fix.id, &sakura.id).unwrap();
    assert!(texts_of(&sakura).contains(&("face/0Mouth.buf".into(), "m".into())));
    assert!(loose_fixes(&list()).is_empty() && !Path::new(&fix.path).exists() && list().iter().all(|m| m.id != fix.id));
    assert_eq!(list().iter().find(|m| m.id == sakura.id).map(|m| m.enabled), Some(on));
    // Undo
    crate::backups::restore(&db.lock().unwrap(), o.undo.as_ref().unwrap()).unwrap();
    assert_eq!(texts_of(&sakura), before);
    let trashed = crate::library::trash_list(&db.lock().unwrap(), "zzz").unwrap().into_iter().find(|e| e.mod_id == fix.id).unwrap().id;
    crate::library::trash_restore(&db.lock().unwrap(), trashed).unwrap();
    crate::library::put_back(&db, "zzz", &o.was).unwrap();
    let back = list().into_iter().find(|m| m.id == fix.id).unwrap();
    assert_eq!((loose_fixes(&list()).len(), back.enabled, back.standby), (1, was.enabled, was.standby));
    // in again, and then the mod's own update
    move_in(&db, &data, "zzz", &fix.id, &sakura.id).unwrap();
    let up = InstallMeta { replaces: Some(sakura.id.clone()), character: Some("Ellen Joe".into()), ..page("Ellen Sakura Dress v1.2", 90) };
    let o = put_now(&db, &data, &up, &[("Sakura/Body.ini", &draws("Body", "3333aabb")), ("Sakura/Body.ib", "y")], &[]);
    assert!(o.notes.iter().any(|n| n == "This update took out Ellen 3.2 face fix + blink, which had gone into the mod. Install it again if you still want it"), "{:?}", o.notes);
}

/// A path past 259 characters can't be opened by the game's loader: the mod's folder gets a shorter name, its files keep
/// theirs.
#[test]
fn a_long_path_gets_a_shorter_folder() {
    let t = Tmp::new("treelong");
    let mods = t.0.join("Mods");
    let (db, data) = (test_db(&mods), t.0.join("data"));
    let room = 259 - mods.join("Other").to_string_lossy().encode_utf16().count() - "DISABLED ".len() - 6;
    let file = format!("Textures/{}.dds", "x".repeat(room - 20 - "Textures/.dds".len()));
    let ini = format!("[TextureOverrideA]\nhash = 0011aabb\nthis = ResourceA\n[ResourceA]\nfilename = {file}\n");
    let o = install(&db, &data, &page("A name of a mod that goes on and on", 70), &[("a.ini", &ini), (&file, "x")]);
    let m = &o.installed[0];
    assert_eq!((m.name.as_str(), m.folder.as_str()), ("A name of a mod that goes on and on", "DISABLED A name of a mod that"));
    assert!(Path::new(&m.path).join(&file).to_string_lossy().encode_utf16().count() <= 259);
}

/// The page gives the password of a locked archive. When it isn't the right one, the message shows it.
#[test]
fn a_password_from_the_page_opens_the_archive() {
    use zip::unstable::write::FileOptionsExt;
    let t = Tmp::new("treelock");
    let data = t.0.join("data");
    let locked = t.0.join("coat.zip");
    let mut z = zip::ZipWriter::new(fs::File::create(&locked).unwrap());
    z.start_file("Coat/coat.ini", zip::write::SimpleFileOptions::default().with_deprecated_encryption(b"right")).unwrap();
    std::io::Write::write_all(&mut z, draws("Coat", "0011aabb").as_bytes()).unwrap();
    z.finish().unwrap();
    let open = |words: &[&str]| stage_with(&data, &locked, &words.iter().map(|w| w.to_string()).collect::<Vec<_>>());
    assert!(open(&["wrong", "right"]).unwrap().join("Coat/coat.ini").is_file());
    let said = open(&["wrong"]).unwrap_err().to_string();
    assert!(said.contains("with the one on the mod's page (wrong)"), "{said}");
    assert!(open(&[]).unwrap_err().to_string().starts_with("This archive has a password, which gachamod can't open"));
}
