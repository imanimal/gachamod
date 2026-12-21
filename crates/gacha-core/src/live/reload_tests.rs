//! Turning mods off unequips them in the running game without a reload, on every path that can (item 17), and one
//! action asks for at most one reload (item 6a). Each test runs on a temporary Mods tree with a faked running game
//! (`launch::TEST_RUNNING`) and keys that reach it (`TEST_TAPS`). Nothing here touches a real game folder.
use super::*;
use crate::db::Shared;
use crate::devtools::{press_tests::presses, reload_requests};
use crate::library::{self, CharacterRef, MetaPatch};
use std::sync::{Arc, Mutex};
use std::time::Instant;

const DRAWS: &str = "[TextureOverrideBody]\nhash = 0011aabb\nib = ResourceIB\ndrawindexed = auto\n";

struct Tree { root: PathBuf, mods: PathBuf }

impl Tree {
    fn new(tag: &str) -> Self {
        let root = std::env::temp_dir().join(format!("gachamod-test-reload-{tag}-{}-{}", std::process::id(), library::new_id()));
        let mods = root.join("ZZMI").join("Mods");
        std::fs::create_dir_all(&mods).unwrap();
        Tree { mods, root }
    }
    fn db(&self) -> Shared {
        let db = Db::memory().unwrap();
        crate::games::save_paths(&db, "zzz", &crate::games::GamePaths {
            importer_dir: Some(self.root.join("ZZMI").to_string_lossy().into_owned()),
            mods_dir: Some(self.mods.to_string_lossy().into_owned()),
            ..Default::default()
        }).unwrap();
        let chars = ["Belle", "Ellen Joe", "Jane Doe"].map(|n| CharacterRef { name: n.into(), ..Default::default() });
        library::characters_sync(&db, "zzz", &chars).unwrap();
        Arc::new(Mutex::new(db))
    }
    fn add(&self, rel: &str, ini: &str) {
        let d = self.mods.join(rel);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("mod.ini"), ini).unwrap();
    }
    /// Scan, then make every mod live ("every character"), and return the mods by name.
    fn live(&self, db: &Shared) -> HashMap<String, String> {
        let list = library::scan(db, "zzz").unwrap();
        set_all(&db.lock().unwrap(), "zzz", true).unwrap();
        list.into_iter().map(|m| (m.name, m.id)).collect()
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        crate::launch::TEST_RUNNING.with(|r| r.set(false));
        TEST_TAPS.with(|t| t.set(false));
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// The game runs from here on and has loaded what is on now; the keys reach it.
fn game_starts(db: &Shared) {
    crate::launch::TEST_RUNNING.with(|r| r.set(true));
    TEST_TAPS.with(|t| t.set(true));
    note_loaded(&db.lock().unwrap(), "zzz");
    reload_requests();
}

fn row(db: &Shared, id: &str) -> ModEntry { library::get(&db.lock().unwrap(), "zzz", id).unwrap() }
fn renamed(db: &Shared, id: &str) -> bool { row(db, id).rel_path.split('/').any(library::is_disabled_name) }
fn showing(db: &Shared, id: &str) -> bool {
    let store = load(&db.lock().unwrap(), "zzz");
    store.groups.iter().any(|g| g.slots.iter().any(|s| s.mod_id == id && s.slot == g.active))
}
fn picks_sent(db: &Shared) -> Vec<(u32, u32)> {
    let mut out = sends(|q| q.iter().filter(|(g, ..)| g == "zzz").map(|(_, n, s)| (*n, *s)).collect::<Vec<_>>());
    flush_sends(db);
    out.dedup();
    out
}
fn off(db: &Shared, ids: &[&String]) -> ModChange {
    let ids: Vec<String> = ids.iter().map(|s| (*s).clone()).collect();
    library::set_enabled(&db.lock().unwrap(), "zzz", &ids, false).unwrap()
}

#[test]
fn a_mod_with_no_character_goes_off_live() {
    let t = Tree::new("nochar");
    t.add("Ellen Joe/Maid", DRAWS);
    t.add("Brighter Bangboo", DRAWS);
    let db = t.db();
    let by = t.live(&db);
    let tweak = &by["Brighter Bangboo"];
    assert!(row(&db, tweak).enabled && showing(&db, tweak), "a mod of its own switches in game too");
    let ini = std::fs::read_to_string(t.mods.join("Brighter Bangboo").join("mod.ini")).unwrap();
    assert!(ini.contains("if $\\gachamod\\live\\g") && !ini.contains(SEEN), "gated, and never tells the menu a character is on screen: {ini}");
    // no page of its own in the menu or the in-game panel
    assert_eq!(info(&db.lock().unwrap(), "zzz").unwrap().groups.len(), 1);

    game_starts(&db);
    let ch = off(&db, &[tweak]);
    assert!(!renamed(&db, tweak) && !showing(&db, tweak), "{:?}", ch.notes);
    assert!(reload_requests().is_empty(), "no reload: {:?}", ch.notes);
    assert!(!picks_sent(&db).is_empty());
}

#[test]
fn a_sub_mod_goes_off_live_with_its_parent() {
    let t = Tree::new("submod");
    t.add("Ellen Joe/Maid", DRAWS);
    t.add("Ellen Joe/Bunny", DRAWS);
    t.add("Ellen Joe/Hair Recolour", "[TextureOverrideHair]\nhash = 22cc44dd\nps-t0 = ResourceHair\n");
    let db = t.db();
    let list = library::scan(&db, "zzz").unwrap();
    let by: HashMap<String, String> = list.into_iter().map(|m| (m.name, m.id)).collect();
    let (maid, hair) = (&by["Maid"], &by["Hair Recolour"]);
    library::update_meta(&db.lock().unwrap(), "zzz", hair, &MetaPatch { parent: Some(maid.clone()), ..Default::default() }).unwrap();
    set_all(&db.lock().unwrap(), "zzz", true).unwrap();
    let store = load(&db.lock().unwrap(), "zzz");
    let (pg, ps) = slot_of(&store, maid).unwrap();
    let ini = std::fs::read_to_string(t.mods.join("Ellen Joe").join("Hair Recolour").join("mod.ini")).unwrap();
    assert!(ini.contains(&format!("&& {}", gate(pg, ps))), "the sub-mod draws only while its parent shows: {ini}");

    game_starts(&db);
    off(&db, &[maid]);
    assert!(!renamed(&db, maid) && !renamed(&db, hair), "nothing renamed");
    assert!(!showing(&db, maid));
    assert!(reload_requests().is_empty());
}

#[test]
fn a_mod_the_game_loaded_ungated_needs_one_reload_to_hide() {
    let t = Tree::new("after-start");
    t.add("Ellen Joe/Maid", DRAWS);
    t.add("Ellen Joe/DISABLED Bunny", DRAWS);
    let db = t.db();
    library::scan(&db, "zzz").unwrap();
    // the game loads Maid as a plain mod; then the app makes Ellen live while it runs
    game_starts(&db);
    let by = t.live(&db);
    let (maid, bunny) = (&by["Maid"], &by["Bunny"]);
    reload_requests();
    assert!(!shows_in_game("zzz", bunny), "Bunny's folder came on after the game started");
    assert!(!hides_in_game("zzz", maid), "the game draws Maid without its gate");
    let ch = off(&db, &[maid]);
    assert!(ch.notes.iter().any(|n| n == "It goes away after the game reloads"), "{:?}", ch.notes);
    assert_eq!(reload_requests().len(), 1, "the steady line asks for one reload");
    // after the reload the game has the gates: switching is live again
    note_loaded(&db.lock().unwrap(), "zzz");
    library::set_enabled(&db.lock().unwrap(), "zzz", std::slice::from_ref(bunny), true).unwrap();
    off(&db, &[bunny]);
    assert!(reload_requests().is_empty());
}

#[test]
fn a_mod_turned_on_after_the_game_started_goes_off_live() {
    let t = Tree::new("on-after");
    t.add("Ellen Joe/Maid", DRAWS);
    t.add("Ellen Joe/Bunny", DRAWS);
    let db = t.db();
    let by = t.live(&db);
    let bunny = &by["Bunny"];
    library::apply_folders(&db.lock().unwrap(), "zzz", &[(bunny.clone(), false)]).unwrap();
    game_starts(&db);
    // Bunny's folder comes on while the game runs: picking it needs a reload, which the line asks for
    let ch = library::set_enabled(&db.lock().unwrap(), "zzz", std::slice::from_ref(bunny), true).unwrap();
    assert!(ch.notes.iter().any(|n| n == "It shows after the game reloads"), "{:?}", ch.notes);
    assert!(!reload_requests().is_empty());
    // turning it off again hides nothing the game has: live, no second reload
    off(&db, &[bunny]);
    assert!(reload_requests().is_empty());
}

#[test]
fn a_profile_switch_is_live_and_never_presses_the_key() {
    let t = Tree::new("profile");
    t.add("Ellen Joe/Maid", DRAWS);
    t.add("Ellen Joe/Bunny", DRAWS);
    t.add("Jane Doe/Detective", DRAWS);
    t.add("Jane Doe/Casual", DRAWS);
    let db = t.db();
    let by = t.live(&db);
    let d = db.lock().unwrap();
    let home = crate::profiles::list(&d, "zzz").unwrap()[0].id;
    let other = crate::profiles::create(&d, "zzz", "Night out", Some(home)).unwrap().id;
    crate::profiles::set_mods(&d, other, &[by["Bunny"].clone(), by["Casual"].clone()], true).unwrap();
    crate::profiles::set_mods(&d, other, &[by["Maid"].clone(), by["Detective"].clone()], false).unwrap();
    drop(d);
    game_starts(&db);
    let r = crate::profiles::activate(&db.lock().unwrap(), other).unwrap();
    assert!(showing(&db, &by["Bunny"]) && showing(&db, &by["Casual"]));
    assert!(reload_requests().is_empty(), "no reload: {:?}", r.change.notes);
    assert!(!crate::devtools::auto_reload_on(&db.lock().unwrap(), "zzz"), "nothing presses the key by default");
    crate::profiles::activate(&db.lock().unwrap(), home).unwrap();
    assert!(reload_requests().is_empty());
}

#[test]
fn a_one_skin_swap_is_live() {
    let t = Tree::new("swap");
    t.add("Ellen Joe/Maid", DRAWS);
    t.add("Ellen Joe/Bunny", DRAWS);
    let db = t.db();
    let by = t.live(&db);
    game_starts(&db);
    library::set_enabled(&db.lock().unwrap(), "zzz", std::slice::from_ref(&by["Bunny"]), true).unwrap();
    assert!(showing(&db, &by["Bunny"]) && !showing(&db, &by["Maid"]));
    assert!(!renamed(&db, &by["Maid"]));
    assert!(reload_requests().is_empty());
}

#[test]
fn bulk_off_is_live() {
    let t = Tree::new("bulk");
    t.add("Ellen Joe/Maid", DRAWS);
    t.add("Jane Doe/Casual", DRAWS);
    t.add("Brighter Bangboo", DRAWS);
    let db = t.db();
    let by = t.live(&db);
    game_starts(&db);
    let all: Vec<&String> = by.values().collect();
    off(&db, &all);
    assert!(by.values().all(|id| !showing(&db, id) && !renamed(&db, id)));
    assert!(reload_requests().is_empty());
    assert_eq!(picks_sent(&db).len(), 3, "one key send per group");
}

#[test]
fn a_mod_sent_to_the_trash_goes_off_live_first() {
    let t = Tree::new("trash");
    t.add("Ellen Joe/Maid", DRAWS);
    t.add("Ellen Joe/Bunny", DRAWS);
    let db = t.db();
    let by = t.live(&db);
    let maid = if showing(&db, &by["Maid"]) { &by["Maid"] } else { &by["Bunny"] };
    game_starts(&db);
    before_remove(&db.lock().unwrap(), "zzz", std::slice::from_ref(maid));
    assert!(!showing(&db, maid));
    assert!(picks_sent(&db).iter().any(|(_, s)| *s == 0), "the game is told to show none");
    assert!(reload_requests().is_empty());
}

#[test]
fn a_showing_mod_whose_folder_went_is_hidden_by_keys() {
    let t = Tree::new("gone");
    t.add("Ellen Joe/Maid", DRAWS);
    t.add("Ellen Joe/Bunny", DRAWS);
    let db = t.db();
    let by = t.live(&db);
    game_starts(&db);
    let (shown, other) = if showing(&db, &by["Maid"]) { ("Maid", "Bunny") } else { ("Bunny", "Maid") };
    // deleted outside gachamod while the game runs (the test's own temporary folder)
    std::fs::remove_dir_all(t.mods.join("Ellen Joe").join(shown)).unwrap();
    library::scan(&db, "zzz").unwrap();
    assert!(!showing(&db, &by[other]));
    assert!(picks_sent(&db).iter().any(|(_, s)| *s == 0));
}

#[test]
fn a_folder_the_game_holds_open_still_goes_off() {
    let t = Tree::new("held");
    t.add("Ellen Joe/Maid", DRAWS);
    t.add("Ellen Joe/Bunny", DRAWS);
    let db = t.db();
    let by = t.live(&db);
    let maid = &by["Maid"];
    game_starts(&db);
    // a file in the folder is open, as the game holds its textures: a rename could fail, a live switch renames nothing
    let held = std::fs::File::open(t.mods.join("Ellen Joe").join("Maid").join("mod.ini")).unwrap();
    off(&db, &[maid]);
    drop(held);
    assert!(!showing(&db, maid) && !renamed(&db, maid));
    assert!(reload_requests().is_empty());
}

#[test]
fn a_skin_not_preloaded_loads_on_demand_with_one_reload() {
    let t = Tree::new("preload");
    for s in ["Maid", "Bunny", "Plain"] { t.add(&format!("Ellen Joe/{s}"), DRAWS); }
    t.add("Jane Doe/Casual", DRAWS);
    t.add("Jane Doe/DISABLED Detective", DRAWS);
    let db = t.db();
    db.lock().unwrap().set_setting(&format!("zzz.{PRELOAD}"), "soon").unwrap();
    let list = library::scan(&db, "zzz").unwrap();
    let by: HashMap<String, String> = list.into_iter().map(|m| (m.name, m.id)).collect();
    // Ellen was switched lately; Jane wasn't
    let mut store = load(&db.lock().unwrap(), "zzz");
    store.recent = vec!["Ellen Joe".into()];
    save(&db.lock().unwrap(), "zzz", &store).unwrap();
    set_all(&db.lock().unwrap(), "zzz", true).unwrap();
    assert!(row(&db, &by["Bunny"]).loaded() && row(&db, &by["Plain"]).loaded(), "a recent character's skins stay loaded");
    assert!(!row(&db, &by["Detective"]).loaded(), "the others wait");

    game_starts(&db);
    let ch = library::set_enabled(&db.lock().unwrap(), "zzz", std::slice::from_ref(&by["Detective"]), true).unwrap();
    assert!(ch.notes.iter().any(|n| n == "It shows after the game reloads"), "{:?}", ch.notes);
    let marks: Vec<Instant> = reload_requests().into_iter().map(|(_, at)| at).collect();
    assert_eq!(presses(&marks, Instant::now()), 1, "one reload loads it");
    // every skin stays loaded with the setting off (the default)
    db.lock().unwrap().set_setting(&format!("zzz.{PRELOAD}"), "all").unwrap();
    assert!(preload_all(&db.lock().unwrap(), "zzz"));
}

#[test]
fn a_closed_game_loads_only_what_it_may_switch_to_soon() {
    let t = Tree::new("trim");
    for s in ["Maid", "Bunny"] { t.add(&format!("Ellen Joe/{s}"), DRAWS); }
    for s in ["Casual", "Detective"] { t.add(&format!("Jane Doe/{s}"), DRAWS); }
    let db = t.db();
    let by = t.live(&db);
    assert!(row(&db, &by["Detective"]).standby || row(&db, &by["Casual"]).standby);
    let d = db.lock().unwrap();
    d.set_setting(&format!("zzz.{PRELOAD}"), "soon").unwrap();
    let mut store = load(&d, "zzz");
    store.recent = vec!["Ellen Joe".into()];
    save(&d, "zzz", &store).unwrap();
    assert!(trim_preloads(&d, "zzz"));
    drop(d);
    let jane_standby = if row(&db, &by["Casual"]).enabled { &by["Detective"] } else { &by["Casual"] };
    assert!(!row(&db, jane_standby).loaded(), "Jane's skin on standby is no longer loaded");
    assert!(row(&db, &by["Maid"]).loaded() && row(&db, &by["Bunny"]).loaded(), "Ellen's stay");
}

// ── one action, one reload (item 6a) ──

#[test]
fn one_mod_forced_on_is_one_reload() {
    let t = Tree::new("forced");
    t.add("Ellen Joe/Maid", DRAWS);
    t.add("Ellen Joe/DISABLED Bunny", DRAWS);
    let db = t.db();
    let list = library::scan(&db, "zzz").unwrap();
    let bunny = list.iter().find(|m| m.name == "Bunny").unwrap().id.clone();
    game_starts(&db);
    library::set_enabled(&db.lock().unwrap(), "zzz", &[bunny], true).unwrap();
    let marks: Vec<Instant> = reload_requests().into_iter().map(|(_, at)| at).collect();
    assert!(!marks.is_empty());
    assert_eq!(presses(&marks, Instant::now()), 1);
}

#[test]
fn a_profile_switch_with_plain_mods_is_one_reload() {
    let t = Tree::new("profile-plain");
    for s in ["Maid", "DISABLED Bunny"] { t.add(&format!("Ellen Joe/{s}"), DRAWS); }
    for s in ["Casual", "DISABLED Detective"] { t.add(&format!("Jane Doe/{s}"), DRAWS); }
    let db = t.db();
    let by: HashMap<String, String> = library::scan(&db, "zzz").unwrap().into_iter().map(|m| (m.name, m.id)).collect();
    let d = db.lock().unwrap();
    let home = crate::profiles::list(&d, "zzz").unwrap()[0].id;
    let other = crate::profiles::create(&d, "zzz", "Night out", Some(home)).unwrap().id;
    crate::profiles::set_mods(&d, other, &[by["Bunny"].clone(), by["Detective"].clone()], true).unwrap();
    drop(d);
    game_starts(&db);
    crate::profiles::activate(&db.lock().unwrap(), other).unwrap();
    let marks: Vec<Instant> = reload_requests().into_iter().map(|(_, at)| at).collect();
    assert_eq!(presses(&marks, Instant::now()), 1, "four folders renamed, one reload");
}

#[test]
fn a_fix_applied_to_three_mods_is_one_reload() {
    let t = Tree::new("fix3");
    let blend = "[TextureOverrideBelleBlend]\nhash = d7ca821f\nvb2 = ResourceBlend\n";
    for s in ["Belle/Bunny Belle", "Belle/Maid Belle", "Belle/Cafe Belle"] { t.add(s, blend); }
    let db = t.db();
    let ids: Vec<String> = library::scan(&db, "zzz").unwrap().into_iter().map(|m| m.id).collect();
    game_starts(&db);
    let started = Instant::now();
    let out = crate::fixes::fix(&db, "zzz", &ids).unwrap();
    assert_eq!(out.changed.len(), 3, "{:?}", out.skipped);
    let marks: Vec<Instant> = reload_requests().into_iter().map(|(_, at)| at).collect();
    assert!(marks.len() <= 1, "one request for the batch");
    assert_eq!(presses(&marks, Instant::now().max(started)), 1);
}

// ── the steady line goes once the game reloaded (item 6) ──

#[test]
fn the_load_counter_says_when_the_game_reloaded() {
    let t = Tree::new("loads");
    let db = t.db();
    let d = db.lock().unwrap();
    assert_eq!(loads(&d, "zzz"), None, "no counter: the app can't tell");
    write_counter(&d, "zzz");
    let ini = std::fs::read_to_string(t.mods.join(DIR).join(COUNTER)).unwrap();
    assert!(ini.contains("namespace = gachamod\\loads") && ini.contains("global persist $n = 0") && ini.contains("$n = $n + 1"));
    assert_eq!(loads(&d, "zzz"), Some(0), "the game hasn't saved a count yet");
    std::fs::write(t.root.join("ZZMI").join("d3dx_user.ini"), "[Constants]\n$\\gachamod\\loads\\n = 3\n").unwrap();
    assert_eq!(loads(&d, "zzz"), Some(3));
}

#[test]
fn the_drawn_menu_left_open_is_closed_while_the_game_is_closed() {
    let t = Tree::new("menu-open");
    t.add("Ellen Joe/Maid", DRAWS);
    t.add("Ellen Joe/Bunny", DRAWS);
    let db = t.db();
    t.live(&db);
    let user = t.root.join("ZZMI").join("d3dx_user.ini");
    std::fs::write(&user, "[Constants]\n$\\gachamod\\live\\open = 1\n").unwrap();
    load_synced(&db.lock().unwrap(), "zzz");
    let saved = crate::ini::user_values(&t.root.join("ZZMI"), "gachamod\\live\\");
    assert!(saved.iter().any(|(k, v)| k == "open" && v.parse::<f64>().is_ok_and(|x| x == 0.0)), "{saved:?}");
}
