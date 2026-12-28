//! Every manager's fake library (fixtures.rs) brought in the way the app does it: names, characters, links,
//! pictures, on and off, and presets as profiles; Undo takes it back; the other manager's files never change.

use super::*;
use crate::fixtures::{self, FakeMod};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// What a manager can carry over, so each test checks only that.
#[derive(Clone, Copy)]
struct Can { links: bool, pictures: bool }

const ALL: Can = Can { links: true, pictures: true };
const NO_LINKS: Can = Can { links: false, pictures: true };

struct Fx {
    root: PathBuf,
    db: Shared,
    env: Env,
    list: Vec<FakeMod>,
    files: Vec<PathBuf>,
}

impl Drop for Fx {
    fn drop(&mut self) {
        // the database is in the folder, which Windows keeps while it is open
        self.db = Arc::new(Mutex::new(Db::memory().unwrap()));
        // a scan's thumbnails are still being made there for a moment
        for _ in 0..50 {
            if fs::remove_dir_all(&self.root).is_ok() { break; }
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
    }
}

fn fx(key: &str, game: &str) -> Fx { fx_of(key, game, fixtures::catalog(game)) }

fn fx_of(key: &str, game: &str, list: Vec<FakeMod>) -> Fx {
    let root = std::env::temp_dir().join(format!("gachamod-fx-{key}-{}", library::new_id()));
    let (info, list) = fixtures::build_from(&root, game, Some(key), list).unwrap();
    let def = games::def(game).unwrap();
    fs::create_dir_all(root.join("data")).unwrap();
    let db = Db::open(&root.join("data").join("gachamod.db")).unwrap();
    games::save_paths(&db, game, &games::GamePaths {
        mods_dir: Some(info.mods_dir.to_string_lossy().into()),
        importer_dir: Some(fixtures::importer_dir(&root, def).to_string_lossy().into()),
        game_dir: Some(fixtures::game_dir(&root, def).to_string_lossy().into()),
        via_xxmi: def.xxmi,
    }).unwrap();
    let roster: Vec<library::CharacterRef> = fixtures::characters(game).iter().map(|c| library::CharacterRef { name: c.to_string(), ..Default::default() }).collect();
    library::characters_sync(&db, game, &roster).unwrap();
    let home = fixtures::home(&root);
    let env = Env {
        game: game.into(), mods: info.mods_dir.clone(), roaming: Some(fixtures::roaming(&root)), local: Some(fixtures::local(&root)), home: Some(home.clone()),
        search: vec![home.join("Desktop"), home.join("Downloads"), home.join("Documents"), fixtures::local(&root), fixtures::game_dir(&root, def)], picked: None, library: Default::default(), known: Default::default(),
    };
    Fx { root, db: Arc::new(Mutex::new(db)), env, list, files: info.manager_files }
}

/// Every byte of the manager's files and folders outside Mods.
fn snapshot(paths: &[PathBuf]) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    for p in paths {
        for e in walkdir::WalkDir::new(p).follow_links(false).into_iter().flatten().filter(|e| e.file_type().is_file()) {
            out.insert(e.path().to_string_lossy().into_owned(), fs::read(e.path()).unwrap_or_default());
        }
    }
    out
}

fn entries(f: &Fx) -> Vec<ModEntry> { library::list(&f.db.lock().unwrap(), &f.env.game).unwrap() }

fn profiles_now(f: &Fx) -> Vec<(String, usize)> {
    let d = f.db.lock().unwrap();
    profiles::list(&d, &f.env.game).unwrap().into_iter().map(|p| (p.name.clone(), profiles::members(&d, p.id).unwrap().len())).collect()
}

/// The managers with a file of their own in each mod's folder, and a game each serves.
const KEEP_A_FILE: &[(&str, &str)] = &[
    ("jasm", "gi"), ("xxmm", "zzz"), ("zzmm", "zzz"), ("peaky", "zzz"), ("wzmm", "zzz"), ("gimm", "gi"), ("ssi", "gi"), ("emmm", "gi"),
    ("fairy", "zzz"), ("wuwamoma", "ww"), ("nrmm", "zzz"), ("flairx", "gi"), ("hestia", "ef"), ("d3dxplus", "gi"),
];

/// Whether a mod with variants is one mod in gachamod, its variants the parts, like an install of it. Not where nothing
/// in the folder says that it is one: each variant is a mod then.
fn is_one(m: &FakeMod, key: &str) -> bool {
    KEEP_A_FILE.iter().any(|(k, _)| *k == key) || match key {
        // moved by the folder, or unpacked and copied in from a manager that keeps the details elsewhere
        "imm" | "d3dxsm" | "acgcag" => true,
        // the ones that are on lie in Mods already, as copies with nothing of the manager's in them
        // off, so in the manager's own folder
        "hoyomm" | "modswapper" | "modmanager" | "butler" | "linked" | "uyujkk" => !m.on,
        // what it installed from GameBanana says so in its folder
        "efmimm" => !m.on || m.gb.is_some(),
        k if k.starts_with(loaders::ID) => true,
        _ => false,
    }
}

/// Each fake mod is in the library once, with its name, character, link, picture and on/off state, and its variants
/// as they were.
fn check(f: &Fx, can: Can, key: &str) {
    let list = entries(f);
    for m in &f.list {
        let holds = |e: &&ModEntry| walkdir::WalkDir::new(&e.path).follow_links(true).into_iter().flatten()
            .any(|x| x.file_name() == "mod.ini" && fs::read_to_string(x.path()).is_ok_and(|t| t.contains(&m.hash)));
        let mine: Vec<&ModEntry> = list.iter().filter(holds).collect();
        if m.variants && !is_one(m, key) {
            let mut found: Vec<(&str, bool, Option<&str>)> = mine.iter().map(|e| (library::display_folder(&e.folder), e.enabled, e.character.as_deref())).collect();
            found.sort();
            assert_eq!(found, [("Day", m.on, Some(m.character)), ("Night", false, Some(m.character))], "{key}: {}", m.name);
            continue;
        }
        assert_eq!(mine.len(), 1, "{key}: {} is {:?}", m.name, mine.iter().map(|e| (&e.name, &e.rel_path)).collect::<Vec<_>>());
        // Hestia's box around a mod that is off isn't a part
        if m.variants && !(key == "hestia" && !m.on) {
            let parts: Vec<(String, bool)> = library::parts_in(Path::new(&mine[0].path)).into_iter().map(|p| (p.name, p.enabled)).collect();
            assert_eq!(parts, [("Day".to_string(), true), ("Night".to_string(), false)], "{key}: {} parts", m.name);
        }
        let found: Vec<&ModEntry> = list.iter().filter(|e| e.name == m.name).collect();
        assert_eq!(found.len(), 1, "{key}: {} is there {} times: {:?}", m.name, found.len(), list.iter().map(|e| (&e.name, &e.rel_path)).collect::<Vec<_>>());
        let e = found[0];
        assert_eq!(e.character.as_deref(), Some(m.character), "{key}: {} character ({})", m.name, e.rel_path);
        assert_eq!(e.enabled, m.on, "{key}: {} on/off ({})", m.name, e.rel_path);
        if can.links { assert_eq!(e.source.as_ref().map(|s| s.mod_id), m.gb, "{key}: {} link", m.name); }
        if can.pictures { assert_eq!(e.preview.is_some(), m.picture, "{key}: {} picture ({:?})", m.name, e.preview); }
    }
}

fn on_count(f: &Fx) -> usize { f.list.iter().filter(|m| m.on).count() }

/// A profile with `n` mods, named `name` or `name (<manager>)` when gachamod had one by that name.
fn has_profile(f: &Fx, name: &str, n: usize) {
    let now = profiles_now(f);
    let p = now.iter().find(|(p, _)| p == name || p.starts_with(&format!("{name} (")))
        .unwrap_or_else(|| panic!("no profile {name}: {now:?}"));
    assert_eq!(p.1, n, "profile {name}");
}

/// Scan like the app did before, bring the manager in, check, undo, check again.
fn bring_in(f: &Fx, id: &str, can: Can, profiles: &[(&str, usize)]) {
    library::scan(&f.db, &f.env.game).unwrap();
    let before = entries(f).len();
    let profiles_before = profiles_now(f).len();
    let src = read_all(&f.env).into_iter().find(|s| s.id == id).unwrap_or_else(|| panic!("{id} not found"));
    let mut watch = f.files.clone();
    watch.extend(src.library.clone());
    let kept = snapshot(&watch);
    // the player reads "12 of 24" of the mods it brings in, and nothing else is counted there. One needs no number
    let mods = |n: usize| if n > 1 { n } else { 0 };
    let outside = mods(src.outside.iter().filter(|o| o.shown.is_none()).count());
    let (res, said) = crate::progress::counted(|| run(&f.db, &f.env, src, Mode::Copy).unwrap());
    assert_eq!(said, outside, "{id}: mods counted");
    assert!(!res.notes.iter().any(|n| n.contains("Couldn't")), "{id}: {:?}", res.notes);
    check(f, can, id);
    for (name, n) in profiles { has_profile(f, name, *n); }
    // (what gachamod learned about a mod that is linked goes in its own file there, which Undo puts back)
    let theirs = |mut all: BTreeMap<String, Vec<u8>>| { all.retain(|p, _| !p.ends_with(crate::model::SIDECAR_FILE)); all };
    let (now, was) = (theirs(snapshot(&watch)), theirs(kept.clone()));
    let changed: Vec<&String> = now.keys().chain(was.keys()).filter(|p| now.get(*p) != was.get(*p)).collect();
    assert!(changed.is_empty(), "{id} changed the other manager's files: {changed:?}");

    let (left, said) = crate::progress::counted(|| undo(&f.db, &f.root.join("data"), &res.undo).unwrap());
    assert_eq!(said, mods(res.undo.placed.len()), "{id}: mods counted on the way back");
    assert!(left.is_empty(), "{id}: {left:?}");
    assert_eq!(entries(f).len(), before, "{id}: undo left copies");
    assert_eq!(profiles_now(f).len(), profiles_before, "{id}: undo left profiles");
    assert_eq!(snapshot(&watch), kept, "{id} undo changed the other manager's files");
}

#[test]
fn jasm() {
    let f = fx("jasm", "gi");
    bring_in(&f, "jasm", ALL, &[("Daily", on_count(&f)), ("Alt looks", 4)]);
}

/// Undo said nothing while copies stayed, seen when a program held their folders for a moment (2026-12-27).
#[test]
#[cfg(windows)]
fn undo_says_what_another_program_holds() {
    use std::os::windows::fs::OpenOptionsExt;
    for lets_go in [true, false] {
        let f = fx("wzmm", "zzz");
        library::scan(&f.db, &f.env.game).unwrap();
        let before = entries(&f).len();
        let src = read_all(&f.env).into_iter().find(|s| s.id == "wzmm").unwrap();
        let res = run(&f.db, &f.env, src, Mode::Copy).unwrap();
        let copy = entries(&f).into_iter().find(|e| res.undo.placed.iter().any(|p| !p.moved && p.id == e.id)).unwrap();
        let ini = walkdir::WalkDir::new(&copy.path).into_iter().flatten().find(|x| x.file_type().is_file()).unwrap();
        let held = fs::OpenOptions::new().read(true).share_mode(0).open(ini.path()).unwrap();
        // longer than the tries for one folder take
        let other = lets_go.then(|| std::thread::spawn({ let h = held.try_clone().unwrap(); move || { std::thread::sleep(std::time::Duration::from_millis(800)); drop(h); } }));
        let held = if lets_go { drop(held); None } else { Some(held) };
        let left = undo(&f.db, &f.root.join("data"), &res.undo).unwrap();
        if let Some(t) = other { t.join().unwrap(); }
        assert_eq!((left.iter().filter(|n| n.contains(&copy.name)).count(), entries(&f).len() - before), if lets_go { (0, 0) } else { (1, 1) }, "{left:?}");
        drop(held);
    }
}

#[test]
fn xx_mod_manager() {
    let f = fx("xxmm", "zzz");
    bring_in(&f, "xxmm", ALL, &[("Default", on_count(&f)), ("Night out", 5)]);
}

#[test]
fn zzz_modmanager() {
    let f = fx("zzmm", "zzz");
    bring_in(&f, "zzmm", ALL, &[("Daily", on_count(&f)), ("Beach", 4)]);
}

#[test]
fn peaky() {
    let f = fx("peaky", "zzz");
    bring_in(&f, "peaky", ALL, &[("Daily", on_count(&f)), ("Lazy Sunday", 3)]);
}

#[test]
fn wzmm() {
    let f = fx("wzmm", "zzz");
    bring_in(&f, "wzmm", ALL, &[("Squad", 5)]);
}

#[test]
fn gmm() {
    let f = fx("gmm", "gi");
    let party = (0..f.list.len()).filter(|i| i % 3 == 0).count();
    bring_in(&f, "gmm", NO_LINKS, &[("Daily", on_count(&f)), ("Party", party)]);
}

#[test]
fn gimm() {
    let f = fx("gimm", "gi");
    bring_in(&f, "gimm", NO_LINKS, &[]);
}

#[test]
fn hoyomodmanagergo() {
    let f = fx("hoyomm", "zzz");
    let n = on_count(&f);
    bring_in(&f, "hoyomm", ALL, &[("Daily", n), ("Spare", f.list.len() - n)]);
}

#[test]
fn skinselectimpact() {
    let f = fx("ssi", "gi");
    bring_in(&f, "ssi", ALL, &[("Main team", on_count(&f))]);
}

#[test]
fn emmm() {
    let f = fx("emmm", "gi");
    bring_in(&f, "emmm", NO_LINKS, &[("Favourites", on_count(&f))]);
}

#[test]
fn fairys_secret_folder() {
    let f = fx("fairy", "zzz");
    bring_in(&f, "fairy", ALL, &[("Daily", on_count(&f))]);
}

#[test]
fn wuwa_mod_manager() {
    let f = fx("wuwamoma", "ww");
    bring_in(&f, "wuwamoma", ALL, &[("Daily", on_count(&f))]);
}

#[test]
fn gb_mod_manager() {
    let f = fx("gbmm", "gi");
    bring_in(&f, "gbmm", ALL, &[]);
}

#[test]
fn moddeck() {
    let f = fx("moddeck", "zzz");
    // "Alt looks" names two characters (one off mod each); the other characters keep the mods on now
    let named: Vec<&str> = f.list.iter().filter(|m| !m.on).map(|m| m.character).fold(Vec::new(), |mut v, c| { if v.len() < 2 && !v.contains(&c) { v.push(c); } v });
    let others = f.list.iter().filter(|m| m.on && !named.contains(&m.character)).count();
    bring_in(&f, "moddeck", NO_LINKS, &[("Daily", on_count(&f)), ("Alt looks", 2 + others)]);
}

#[test]
fn moddeck_variant_values() {
    let f = fx("moddeck", "zzz");
    library::scan(&f.db, "zzz").unwrap();
    let src = read_all(&f.env).into_iter().find(|s| s.id == "moddeck").unwrap();
    let alt = src.presets.iter().find(|p| p.name == "Alt looks").unwrap();
    let vals: Vec<&VarValue> = alt.entries.iter().flat_map(|e| e.values.iter()).collect();
    assert_eq!(vals.len(), 2, "{vals:?}");
    assert!(vals.iter().all(|v| v.ini.ends_with("mod.ini") && v.var == "swapvar" && v.value == "1"), "{vals:?}");
}

#[test]
fn eous_modify() {
    let f = fx("eous", "zzz");
    bring_in(&f, "eous", NO_LINKS, &[]);
}

#[test]
fn mod_butler() {
    let f = fx("butler", "zzz");
    bring_in(&f, "butler", NO_LINKS, &[("Daily", on_count(&f))]);
}

#[test]
fn nahida_desktop() {
    let f = fx("nahida", "gi");
    let weekend = (0..f.list.len()).filter(|i| i % 4 == 1).count();
    bring_in(&f, "nahida", NO_LINKS, &[("Daily", on_count(&f)), ("Weekend", weekend)]);
}

#[test]
fn d3dxskinmanage() {
    let f = fx("d3dxsm", "gi");
    bring_in(&f, "d3dxsm", NO_LINKS, &[]);
}

#[test]
fn acgcag() {
    let f = fx("acgcag", "gi");
    bring_in(&f, "acgcag", ALL, &[]);
}

#[test]
fn folders_of_off_mods() {
    let f = fx("modswapper", "gi");
    bring_in(&f, "modswapper", NO_LINKS, &[("Daily", on_count(&f))]);
    bring_in(&fx("efmimm", "ef"), "efmimm", ALL, &[]);
    bring_in(&fx("modmanager", "gi"), "modmanager", NO_LINKS, &[]);
}

#[test]
fn flairx() {
    let f = fx("flairx", "gi");
    bring_in(&f, "flairx", ALL, &[("Daily", on_count(&f))]);
}

#[test]
fn hestia() {
    let f = fx("hestia", "ef");
    bring_in(&f, "hestia", ALL, &[("Home", on_count(&f)), ("Travel", 3)]);
}

#[test]
fn d3dxskinmanage_plus() {
    let f = fx("d3dxplus", "gi");
    bring_in(&f, "d3dxplus", ALL, &[("Daily", on_count(&f))]);
}

#[test]
fn integrated_mod_manager_by_uyujkk() {
    let f = fx("uyujkk", "zzz");
    bring_in(&f, "uyujkk", ALL, &[("Daily", on_count(&f))]);
}

#[test]
fn a_loader_without_a_manager() {
    for game in ["gi", "ww"] {
        let mut f = fx("loader", game);
        let root = f.root.clone();
        crate::sandbox::with_root(&root, || {
            f.env.known = loaders::Known::of(&f.db.lock().unwrap(), None).unwrap();
            let id = read_all(&f.env).into_iter().find(Source::folder).unwrap().id;
            bring_in(&f, &id, NO_LINKS, &[]);
        });
    }
}

#[test]
fn links_to_another_managers_folder() {
    let f = fx("linked", "zzz");
    bring_in(&f, "linked", NO_LINKS, &[]);
}

/// Managers whose details sit in each mod folder: the scan alone brings them in, and writes nothing of theirs.
#[test]
fn per_mod_files() {
    for (key, game) in [("flairx", "gi"), ("jasm", "gi"), ("fairy", "zzz")] {
        let f = fx(key, game);
        let kept = snapshot(&f.files);
        library::scan(&f.db, game).unwrap();
        check(&f, ALL, key);
        assert_eq!(snapshot(&f.files), kept, "{key}");
    }
}

/// The details of every mod with this name, all but where it is and how big.
fn details_of(f: &Fx) -> BTreeMap<String, String> {
    entries(f).into_iter().map(|e| {
        let sc = library::read_sidecar(Path::new(&e.path)).unwrap();
        let s = e.source.as_ref().map(|s| (s.mod_id, s.url.clone(), s.submitter.clone()));
        let picture = e.preview.as_deref().and_then(|p| Path::new(p).file_name()).map(|n| n.to_string_lossy().into_owned());
        // a mod's own date, where the manager has one, not the moment the test made its folder
        let date = (sc.installed_at < crate::db::now() - 86_400).then_some(sc.installed_at);
        let options: Vec<(String, String)> = library::saved_vars(&f.db.lock().unwrap(), &f.env.game, &e.id).unwrap().into_iter()
            .map(|v| (v.ini.trim_start_matches("day/").to_string(), format!("{}={}", v.var, v.value))).collect();
        let said = format!("{:?} on={} {s:?} v={:?} tags={:?} notes={:?} adult={} favourite={} {picture:?} {date:?} {options:?}", e.character, e.enabled, e.version, e.tags, e.notes, e.nsfw, e.favorite);
        (e.name, said)
    }).collect()
}

/// Every manager that keeps a file in a mod's folder: a mod with its variants in folders of their own comes in with all
/// that one without variants does, only read by a scan or brought in, and it is one mod on GameBanana. Another scan
/// changes nothing, and what the player changed since stays, also when other managers' details are asked for again.
#[test]
fn a_mod_with_variants_comes_in_like_any_other() {
    for &(key, game) in KEEP_A_FILE {
        let all = |variants: bool| {
            let mut list = fixtures::catalog(game);
            for m in &mut list { m.variants &= variants; }
            let f = fx_of(key, game, list);
            library::scan(&f.db, game).unwrap();
            if let Some(src) = read_all(&f.env).into_iter().find(|s| s.id == key) { run(&f.db, &f.env, src, Mode::Copy).unwrap(); }
            f
        };
        let (with, plain) = (all(true), all(false));
        let (got, want) = (details_of(&with), details_of(&plain));
        assert_eq!(got, want, "{key}");
        let two: Vec<&FakeMod> = with.list.iter().filter(|m| m.variants).collect();
        assert!(got.len() >= with.list.iter().filter(|m| m.on).count() && !two.is_empty(), "{key}");

        // an update is offered for each mod's page once
        let pages: Vec<u64> = entries(&with).iter().filter_map(|e| e.source.as_ref().map(|s| s.mod_id)).collect();
        assert_eq!(pages.len(), pages.iter().collect::<HashSet<_>>().len(), "{key}: {pages:?}");

        // another scan: the same rows and files
        let state = || (entries(&with), snapshot(&[with.env.mods.clone()]));
        let before = state();
        library::scan(&with.db, game).unwrap();
        assert_eq!(state(), before, "{key}: a second scan");

        // the player's own words stay
        let one = entries(&with).into_iter().find(|e| e.name == two[0].name).unwrap();
        let patch = library::MetaPatch { name: Some("Mine".into()), notes: Some("my note".into()), tags: Some(vec!["mine".into()]), nsfw: Some(false), favorite: Some(!one.favorite), ..Default::default() };
        library::update_meta(&with.db.lock().unwrap(), game, &one.id, &patch).unwrap();
        let mine = library::get(&with.db.lock().unwrap(), game, &one.id).unwrap();
        assert_eq!((mine.name.as_str(), mine.nsfw), ("Mine", false));
        library::scan(&with.db, game).unwrap();
        crate::managers::import(&with.db, game).unwrap();
        assert_eq!(library::get(&with.db.lock().unwrap(), game, &one.id).unwrap(), mine, "{key}: the player's details");

        // the one that is off turns on whole, with its variants as they were. No Reload picks what shows in its folder
        let Some(off) = entries(&with).into_iter().find(|e| e.name == two[1].name).filter(|_| key != "nrmm") else { continue };
        library::set_enabled(&with.db.lock().unwrap(), game, &[off.id.clone()], true).unwrap();
        library::scan(&with.db, game).unwrap();
        let on = library::get(&with.db.lock().unwrap(), game, &off.id).unwrap();
        let parts: Vec<(String, bool)> = library::parts_in(Path::new(&on.path)).into_iter().map(|p| (p.name, p.enabled)).collect();
        assert_eq!((on.enabled, parts), (true, vec![("Day".to_string(), true), ("Night".to_string(), false)]), "{key}: turned on");
    }
}

#[test]
fn integrated_mod_manager_moves_its_mods() {
    let f = fx("imm", "zzz");
    let config = fixtures::local(&f.root).join("Integrated Mod Manager (IMM)");
    let kept = snapshot(&[config.clone()]);
    let (r, said) = crate::progress::counted(|| crate::imm::takeover_at(&f.db, "zzz", Some(&config)).unwrap());
    assert_eq!((r.added.len(), said), (f.list.len(), f.list.len()), "{:?}", r.notes);
    check(&f, ALL, "imm");
    has_profile(&f, "Daily", on_count(&f));
    has_profile(&f, "Swap day", 4);
    assert_eq!(snapshot(&[config]), kept);
}

#[test]
fn no_reload_mod_manager_moves_its_mods() {
    let f = fx("nrmm", "zzz");
    let (r, said) = crate::progress::counted(|| crate::nrmm::takeover(&f.db, "zzz").unwrap());
    assert_eq!((r.added.len(), said), (f.list.len(), f.list.len()), "{:?}", r.notes);
    check(&f, ALL, "nrmm");
}

/// Detection in a sandbox reads the sandbox's stand-ins, never the real profile folders.
#[test]
fn every_fixture_is_found() {
    for m in fixtures::managers() {
        let game = m.games[0];
        let f = fx(m.key, game);
        let all = read_all(&f.env);
        let found = match m.key {
            "imm" => all.iter().any(|s| s.id == "imm") || !crate::imm::detect_in(&f.db.lock().unwrap(), Some(&fixtures::local(&f.root).join("Integrated Mod Manager (IMM)"))).games.is_empty(),
            "nrmm" => !crate::nrmm::detect(&f.db.lock().unwrap()).unwrap().games.is_empty(),
            "loader" => crate::sandbox::with_root(&f.root, || detect(&f.db, game, None).unwrap()).iter().any(|m| m.folder),
            k => all.iter().any(|s| s.id == k),
        };
        assert!(found, "{} ({game}) not found: {:?}", m.key, all.iter().map(|s| &s.id).collect::<Vec<_>>());
    }
}

/// The app's own detection in a sandbox copy finds a manager in the sandbox's %APPDATA% and one on its Desktop.
#[test]
fn a_sandbox_copy_reads_its_own_user_folders() {
    for (key, game) in [("moddeck", "zzz"), ("d3dxsm", "gi"), ("imm", "zzz")] {
        let f = fx(key, game);
        let found = crate::sandbox::with_root(&f.root, || detect(&f.db, game, None).unwrap());
        assert!(found.iter().any(|m| m.id == key), "{key}: {:?}", found.iter().map(|m| &m.id).collect::<Vec<_>>());
    }
}
