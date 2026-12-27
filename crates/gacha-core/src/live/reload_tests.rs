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

pub(super) struct Tree { pub root: PathBuf, pub mods: PathBuf }

impl Tree {
    pub fn new(tag: &str) -> Self {
        let root = std::env::temp_dir().join(format!("gachamod-test-reload-{tag}-{}-{}", std::process::id(), library::new_id()));
        let mods = root.join("ZZMI").join("Mods");
        std::fs::create_dir_all(&mods).unwrap();
        Tree { mods, root }
    }
    pub fn db(&self) -> Shared {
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
    pub fn add(&self, rel: &str, ini: &str) {
        let d = self.mods.join(rel);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("mod.ini"), ini).unwrap();
    }
    /// Scan, then make every mod live ("every character"), and return the mods by name.
    pub fn live(&self, db: &Shared) -> HashMap<String, String> {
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
pub(super) fn game_starts(db: &Shared) {
    crate::launch::TEST_RUNNING.with(|r| r.set(true));
    TEST_TAPS.with(|t| t.set(true));
    note_loaded(&db.lock().unwrap(), "zzz");
    crate::devtools::reloads::with("zzz", |m| m.content = false);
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
    assert_eq!(crate::devtools::differs(&db, "zzz"), (false, Vec::new()), "the game has every mod already");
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

/// Windows won't rename a folder while a file in it is open. A skin that can't come on changes nothing: the character
/// keeps the one it wears, in the library, in live.ini and in the game.
#[cfg(windows)]
#[test]
fn a_skin_whose_folder_cant_come_on_changes_nothing() {
    let t = cast();
    let db = t.db();
    let by = t.live(&db);
    library::set_enabled(&db.lock().unwrap(), "zzz", &[by["Maid"].clone(), by["Detective"].clone()], true).unwrap();
    library::apply_folders(&db.lock().unwrap(), "zzz", &[(by["Bunny"].clone(), false)]).unwrap();
    game_starts(&db);
    picks_sent(&db);
    let ini = || std::fs::read_to_string(t.mods.join(DIR).join("live.ini")).unwrap();
    let before = ini();
    let held = std::fs::File::open(t.mods.join("Ellen Joe").join("DISABLED Bunny").join("mod.ini")).unwrap();
    let err = library::set_enabled(&db.lock().unwrap(), "zzz", std::slice::from_ref(&by["Bunny"]), true).unwrap_err().to_string();
    assert!(err.contains("DISABLED Bunny"), "{err}");
    assert!(showing(&db, &by["Maid"]) && row(&db, &by["Maid"]).enabled && !row(&db, &by["Bunny"]).loaded());
    assert_eq!((ini(), picks_sent(&db)), (before, vec![]));

    // with another character's skin in the same switch, that one goes through, and a note names the one that didn't
    let both = [(by["Bunny"].clone(), true), (by["Casual"].clone(), true)];
    let ch = library::apply_states(&db.lock().unwrap(), "zzz", &both).unwrap();
    assert!(ch.notes.len() == 1 && ch.notes[0].contains("DISABLED Bunny"), "{:?}", ch.notes);
    assert!(showing(&db, &by["Maid"]) && showing(&db, &by["Casual"]) && !showing(&db, &by["Detective"]));
    assert_eq!(picks_sent(&db).len(), 1);

    // once the file is closed the same click works
    drop(held);
    library::set_enabled(&db.lock().unwrap(), "zzz", std::slice::from_ref(&by["Bunny"]), true).unwrap();
    assert!(showing(&db, &by["Bunny"]) && row(&db, &by["Bunny"]).enabled && !renamed(&db, &by["Bunny"]));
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
    assert!(crate::devtools::reload_owed("zzz"), "and gachamod makes that reload itself, also with automatic reloads off");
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

/// The app closes the drawn menu in the file the game saved, which makes that file new. What it holds is still older
/// than the app's last pick.
#[test]
fn a_menu_left_open_brings_no_old_pick_back() {
    let t = Tree::new("menu-open-pick");
    t.add("Ellen Joe/Maid", DRAWS);
    t.add("Ellen Joe/Bunny", DRAWS);
    let db = t.db();
    let by = t.live(&db);
    let (now, next) = if showing(&db, &by["Maid"]) { ("Maid", "Bunny") } else { ("Bunny", "Maid") };
    let store = load(&db.lock().unwrap(), "zzz");
    let ((group, was), (_, slot)) = (slot_of(&store, &by[now]).unwrap(), slot_of(&store, &by[next]).unwrap());
    let user = t.root.join("ZZMI").join("d3dx_user.ini");
    std::fs::write(&user, format!("[Constants]\n$\\gachamod\\live\\g{group} = {was}\n$\\gachamod\\live\\open = 1\n")).unwrap();
    game_starts(&db);
    pick(&db.lock().unwrap(), "zzz", group, slot).unwrap();
    flush_sends(&db);
    // the game closes before it saved the pick
    crate::launch::TEST_RUNNING.with(|r| r.set(false));
    library::game_closed(&db.lock().unwrap(), "zzz");
    assert!(showing(&db, &by[next]), "the pick made last is the one that counts");
    let saved = crate::ini::user_values(&t.root.join("ZZMI"), "gachamod\\live\\");
    let value = |k: &str| saved.iter().find(|(n, _)| n == k).and_then(|(_, v)| v.parse::<f64>().ok());
    assert_eq!((value(&format!("g{group}")), value("open")), (Some(slot as f64), Some(0.0)), "and the one the game loads next time");
}

// ── the Profiles page of the menu the game draws (item 21) ──

/// Two profiles: the one in use with Maid and Detective on, "Night out" with Bunny and Casual. Returns (home, night out).
fn two_profiles(db: &Shared, by: &HashMap<String, String>) -> (i64, i64) {
    let d = db.lock().unwrap();
    library::set_enabled(&d, "zzz", &[by["Maid"].clone(), by["Detective"].clone()], true).unwrap();
    let home = crate::profiles::list(&d, "zzz").unwrap()[0].id;
    let other = crate::profiles::create(&d, "zzz", "Night out", Some(home)).unwrap().id;
    crate::profiles::set_mods(&d, other, &[by["Bunny"].clone(), by["Casual"].clone()], true).unwrap();
    crate::profiles::set_mods(&d, other, &[by["Maid"].clone(), by["Detective"].clone()], false).unwrap();
    menu_sync(&d, "zzz");
    drop(d);
    assert!(showing(db, &by["Maid"]) && showing(db, &by["Detective"]));
    (home, other)
}

fn cast() -> Tree {
    let t = Tree::new("profiles-drawn");
    for s in ["Ellen Joe/Maid", "Ellen Joe/Bunny", "Jane Doe/Detective", "Jane Doe/Casual"] { t.add(s, DRAWS); }
    t
}

/// What the game saves after a pick on its Profiles page: the count, the profile and what each group shows.
fn game_saves(t: &Tree, count: u32, profile: i64, shows: &[(u32, u32)]) {
    let mut text = format!("[Constants]\n$\\gachamod\\live\\pn = {count}\n$\\gachamod\\live\\pp = {profile}\n");
    for (g, s) in shows { text.push_str(&format!("$\\gachamod\\live\\g{g} = {s}\n")); }
    std::fs::write(t.root.join("ZZMI").join("d3dx_user.ini"), text).unwrap();
}

fn active(db: &Shared, id: i64) -> bool { crate::profiles::get(&db.lock().unwrap(), id).unwrap().active }

#[test]
fn a_profile_picked_in_the_drawn_menu_switches_the_app_once() {
    let t = cast();
    let db = t.db();
    let by = t.live(&db);
    let (home, other) = two_profiles(&db, &by);
    let ini = std::fs::read_to_string(t.mods.join(DIR).join("live.ini")).unwrap();
    assert!(ini.contains(&format!("global $prof = {home}\r\n")) && ini.contains("[CommandListMenuProfilePicks]"), "{ini}");
    let store = load(&db.lock().unwrap(), "zzz");
    let (ellen, bunny) = slot_of(&store, &by["Bunny"]).unwrap();
    let (jane, casual) = slot_of(&store, &by["Casual"]).unwrap();
    let detective = slot_of(&store, &by["Detective"]).unwrap().1;
    // live.ini lists "Night out" with its skins
    assert!(ini.contains(&format!("if $pp == {other}\r\n  $g{ellen} = {bunny}\r\n")) || ini.contains(&format!("if $pp == {other}\r\n  $g{jane} = {casual}\r\n")), "{ini}");
    game_starts(&db);
    picks_sent(&db);

    // the player picks "Night out" in the game: Ellen shows Bunny already, Jane still shows Detective (live.ini older
    // than a change to the profile)
    game_saves(&t, 1, other, &[(ellen, bunny), (jane, detective)]);
    assert!(follow_game(&db.lock().unwrap(), "zzz"), "news for the windows");
    assert!(active(&db, other) && !active(&db, home));
    assert!(showing(&db, &by["Bunny"]) && showing(&db, &by["Casual"]));
    assert_eq!(picks_sent(&db), vec![(jane, casual)], "only the skin the game shows wrong is keyed in, and no mark: the game set it");
    assert!(reload_requests().is_empty(), "every mod switches live");
    // the same count again is old news
    assert!(!follow_game(&db.lock().unwrap(), "zzz"));
    assert!(active(&db, other));
    // back to the first one
    game_saves(&t, 2, home, &[(ellen, slot_of(&store, &by["Maid"]).unwrap().1), (jane, detective)]);
    follow_game(&db.lock().unwrap(), "zzz");
    assert!(active(&db, home) && showing(&db, &by["Maid"]) && showing(&db, &by["Detective"]));
    // a profile that's gone, or the one in use, switches nothing
    game_saves(&t, 3, 99_999, &[]);
    follow_game(&db.lock().unwrap(), "zzz");
    assert!(active(&db, home));
}

/// A mod the switch has to rename can't be renamed. The app stays on the profile in use, and the game gets that one's
/// mark and skins back: until it has them, what it saves is the other profile's and isn't read into this one.
#[cfg(windows)]
#[test]
fn a_drawn_pick_the_app_cant_follow_leaves_the_profile_in_use_alone() {
    let t = cast();
    t.add("Others/Tweak", DRAWS);
    let db = t.db();
    let by = t.live(&db);
    // a plain mod, which only a rename turns off
    let tweak = std::slice::from_ref(&by["Tweak"]);
    remove(&db.lock().unwrap(), "zzz", tweak).unwrap();
    library::set_enabled(&db.lock().unwrap(), "zzz", tweak, true).unwrap();
    let (home, other) = two_profiles(&db, &by);
    crate::profiles::set_mods(&db.lock().unwrap(), other, tweak, false).unwrap();
    let store = load(&db.lock().unwrap(), "zzz");
    let place = |n: &str| slot_of(&store, &by[n]).unwrap();
    let night_out = [place("Bunny"), place("Casual")];
    game_starts(&db);
    picks_sent(&db);

    let held = std::fs::File::open(t.mods.join("Others").join("Tweak").join("mod.ini")).unwrap();
    let kept = || active(&db, home) && !active(&db, other) && showing(&db, &by["Maid"]) && showing(&db, &by["Detective"]);
    for _ in 0..2 {
        // the second save comes before anything could be keyed in
        std::thread::sleep(std::time::Duration::from_millis(30));
        game_saves(&t, 1, other, &night_out);
        assert!(!follow_game(&db.lock().unwrap(), "zzz") && kept());
    }
    let mut sent = picks_sent(&db);
    let mut want = vec![place("Maid"), place("Detective"), (menu::PROFILE_MARK, home as u32)];
    sent.sort_unstable();
    want.sort_unstable();
    assert_eq!(sent, want);
    std::thread::sleep(std::time::Duration::from_millis(30));
    game_saves(&t, 1, home, &[place("Maid"), place("Detective")]);
    follow_game(&db.lock().unwrap(), "zzz");
    assert!(kept());

    // picked again once the file is closed, it switches
    drop(held);
    game_saves(&t, 2, other, &night_out);
    assert!(follow_game(&db.lock().unwrap(), "zzz"));
    assert!(active(&db, other) && showing(&db, &by["Bunny"]) && showing(&db, &by["Casual"]) && !row(&db, &by["Tweak"]).enabled);
}

#[test]
fn a_count_left_from_an_earlier_run_switches_nothing() {
    let t = cast();
    let db = t.db();
    let by = t.live(&db);
    let (home, other) = two_profiles(&db, &by);
    // the game closed after five picks on its Profiles page; the app reads that while it is closed
    game_saves(&t, 5, other, &[]);
    load_synced(&db.lock().unwrap(), "zzz");
    game_starts(&db);
    assert!(!follow_game(&db.lock().unwrap(), "zzz"));
    assert!(active(&db, home));
}

#[test]
fn the_profile_in_use_reaches_the_drawn_menu() {
    let t = cast();
    let db = t.db();
    let by = t.live(&db);
    let (home, other) = two_profiles(&db, &by);
    let prof = || std::fs::read_to_string(t.mods.join(DIR).join("live.ini")).unwrap().lines().find(|l| l.starts_with("global $prof = ")).map(str::to_string);
    // switched in the app with the game closed: live.ini has it for the next start, and nothing is keyed in
    crate::profiles::activate(&db.lock().unwrap(), other).unwrap();
    assert_eq!(prof(), Some(format!("global $prof = {other}")));
    assert!(sends(|q| q.iter().all(|(_, n, _)| *n != menu::PROFILE_MARK)));
    // with the game running the mark is keyed in too, without asking for a reload
    game_starts(&db);
    crate::profiles::activate(&db.lock().unwrap(), home).unwrap();
    assert_eq!(prof(), Some(format!("global $prof = {home}")));
    assert!(picks_sent(&db).contains(&(menu::PROFILE_MARK, home as u32)));
    assert!(reload_requests().is_empty());
    // the game's channel takes the mark
    let ini = std::fs::read_to_string(t.mods.join(DIR).join("live.ini")).unwrap();
    assert!(ini.contains(&format!("if $cg == {}\r\n  $prof = $cv\r\nendif\r\n", menu::PROFILE_MARK)));
}

// ── forms of one character, on together ──

/// An ini that draws a model of its own: mods with other hashes change other things.
fn draws(hash: &str) -> String { DRAWS.replace("0011aabb", hash) }

/// A character with forms that each have a mod: two for the first form, one for each of the others.
fn forms(tag: &str, more: &[&str]) -> (Tree, Shared, HashMap<String, String>) {
    let t = Tree::new(tag);
    t.add("Ellen Joe/First", &draws("0011aabb"));
    t.add("Ellen Joe/First too", &draws("0011aabb"));
    for (i, f) in more.iter().enumerate() { t.add(&format!("Ellen Joe/{f}"), &draws(&format!("77{i}0cc{i}1"))); }
    let db = t.db();
    let by = t.live(&db);
    (t, db, by)
}

/// The mods the running game draws, by name: the ones it loaded whose gates let them, with the picks the keys brought in.
fn drawn(db: &Shared, by: &HashMap<String, String>) -> Vec<String> {
    let store = load(&db.lock().unwrap(), "zzz");
    let mut out: Vec<String> = by.iter().filter(|(_, id)| {
        let (loaded, stale) = in_game_now(|l| l.iter().find(|s| s.game == "zzz").map_or((false, false), |s| (s.loaded.contains(*id), s.stale.contains(*id))));
        let gated = store.groups.iter().any(|g| g.slots.iter().any(|s| s.mod_id == **id));
        let picked = store.groups.iter().any(|g| g.slots.iter().any(|s| s.mod_id == **id && s.slot == g.active));
        loaded && (!gated || stale || picked)
    }).map(|(n, _)| n.clone()).collect();
    out.sort();
    out
}

#[test]
fn forms_of_a_character_switch_with_every_profile() {
    for more in [&["Second"][..], &["Second", "Third"][..]] {
        let (_t, db, by) = forms("forms", more);
        let on = |names: &[&str]| -> Vec<String> { names.iter().map(|n| by[*n].clone()).collect() };
        library::set_enabled(&db.lock().unwrap(), "zzz", &on(&["First"]), true).unwrap();
        for f in more { library::set_enabled(&db.lock().unwrap(), "zzz", &on(&[f]), true).unwrap(); }
        let all: Vec<&str> = std::iter::once("First").chain(more.iter().copied()).collect();
        for n in &all { assert!(row(&db, &by[*n]).enabled, "{n} is on next to the others"); }
        let (home, other, none) = {
            let d = db.lock().unwrap();
            let home = crate::profiles::list(&d, "zzz").unwrap()[0].id;
            let other = crate::profiles::create(&d, "zzz", "Night out", Some(home)).unwrap().id;
            let none = crate::profiles::create(&d, "zzz", "Bare", Some(home)).unwrap().id;
            let every: Vec<String> = by.values().cloned().collect();
            for id in [other, none] { crate::profiles::set_mods(&d, id, &every, false).unwrap(); }
            crate::profiles::set_mods(&d, other, &on(&["First too"]), true).unwrap();
            (home, other, none)
        };
        game_starts(&db);
        assert_eq!(drawn(&db, &by), all);
        for (step, (id, want)) in [(other, vec!["First too"]), (home, all.clone()), (none, vec![]), (other, vec!["First too"]), (none, vec![]), (home, all.clone())].into_iter().enumerate() {
            crate::profiles::activate(&db.lock().unwrap(), id).unwrap();
            flush_sends(&db);
            assert_eq!(drawn(&db, &by), want, "what the game draws after switch {step}, with {} forms", all.len());
            for n in by.keys() { assert_eq!(row(&db, &by[n]).enabled, want.contains(&n.as_str()), "{n} in the app"); }
            assert!(reload_requests().is_empty(), "no reload");
        }
    }
}

#[test]
fn a_form_left_out_by_an_older_version_switches_live_again() {
    let (_t, db, by) = forms("forms-old", &["Second", "Third"]);
    let ids: Vec<String> = ["First too", "Second", "Third"].iter().map(|n| by[*n].clone()).collect();
    {
        // what the older version left: these three are plain mods, two of them off with their folders renamed
        let d = db.lock().unwrap();
        remove(&d, "zzz", &ids).unwrap();
        library::set_enabled(&d, "zzz", &ids[1..], false).unwrap();
        library::set_enabled(&d, "zzz", &[by["First too"].clone()], true).unwrap();
        d.clear_setting("zzz.besideLive").unwrap();
        assert!(ids.iter().all(|i| !groups_by_mod(&d, "zzz").contains_key(i)));
        settle(&d, "zzz");
        let (store, live) = (load(&d, "zzz"), groups_by_mod(&d, "zzz"));
        let page = page_of(&store, "Ellen Joe").unwrap();
        assert_eq!(live[&by["First too"]], page, "it changes what the page's skins change");
        for f in ["Second", "Third"] { assert!(live[&by[f]] != page && !row_in(&d, &by[f]).enabled, "{f} stands beside it, still off"); }
    }
    // each says for the character's page that they are on screen
    let page = page_of(&load(&db.lock().unwrap(), "zzz"), "Ellen Joe").unwrap();
    let ini = std::fs::read_to_string(Path::new(&row(&db, &by["Second"]).path).join("mod.ini")).unwrap();
    assert!(ini.contains(&format!("{SEEN}{page}\n")), "{ini}");
}

fn row_in(d: &Db, id: &str) -> ModEntry { library::get(d, "zzz", id).unwrap() }

#[test]
fn one_skin_goes_for_mods_beside_the_page_too() {
    let (t, db, by) = forms("forms-rule", &["Second"]);
    let on = |n: &str| row(&db, &by[n]).enabled;
    let turn_on = |n: &str| { library::set_enabled(&db.lock().unwrap(), "zzz", &[by[n].clone()], true).unwrap(); };
    turn_on("First");
    turn_on("Second");
    assert!(on("First") && on("Second"));
    // another look of the first form takes only that form's place
    turn_on("First too");
    assert!(!on("First") && on("First too") && on("Second"));
    // another look of the second form, on the page: the one beside it goes
    t.add("Ellen Joe/Second too", &draws("7700cc01"));
    let list = library::scan(&db, "zzz").unwrap();
    let new = list.iter().find(|m| m.name == "Second too").unwrap().id.clone();
    library::set_enabled(&db.lock().unwrap(), "zzz", std::slice::from_ref(&new), true).unwrap();
    assert!(row(&db, &new).enabled && !on("Second") && on("First too"));
}

#[test]
fn a_pick_in_the_menu_turns_off_the_same_parts_beside_the_page() {
    let t = Tree::new("pick-beside");
    // the page shows Dracaene; Black Dress is on beside it, and Redux changes the same parts as Black Dress
    for (n, h) in [("Dracaene", "00aa0001"), ("Black Dress", "00aa0002"), ("DISABLED Redux", "00aa0002")] { t.add(&format!("Belle/{n}"), &draws(h)); }
    let db = t.db();
    let list = library::scan(&db, "zzz").unwrap();
    let id = |n: &str| list.iter().find(|m| m.name == n).unwrap().id.clone();
    let d = db.lock().unwrap();
    set_all(&d, "zzz", true).unwrap();
    let store = load(&d, "zzz");
    let page = store.groups.iter().find(|g| !g.solo && g.character == "Belle").unwrap();
    let slot = page.slots.iter().find(|s| s.mod_id == id("Redux")).unwrap().slot;
    let shown = library::get(&d, "zzz", &page.slots.iter().find(|s| s.slot == page.active).unwrap().mod_id).unwrap().name;
    pick(&d, "zzz", page.n, slot).unwrap();
    let on = |n: &str| row_in(&d, &id(n)).enabled;
    // whichever of the two that were on had the page: Redux shows, Black Dress doesn't
    assert!(on("Redux") && !on("Black Dress"), "the page showed {shown}");
}

#[test]
fn a_mod_the_game_still_draws_is_never_just_off() {
    let t = Tree::new("still-on");
    for s in ["Ellen Joe/Maid", "Ellen Joe/Bunny", "Jane Doe/Suit"] { t.add(s, DRAWS); }
    let db = t.db();
    let by: HashMap<String, String> = library::scan(&db, "zzz").unwrap().into_iter().map(|m| (m.name, m.id)).collect();
    let still = || info(&db.lock().unwrap(), "zzz").unwrap().still_on;
    add(&db.lock().unwrap(), "zzz", &[by["Maid"].clone(), by["Bunny"].clone()]).unwrap();
    game_starts(&db);
    assert!(still().is_empty());
    // a live skin goes at once, a plain mod only when the game reloads
    off(&db, &[&by["Maid"], &by["Suit"]]);
    assert_eq!(still(), vec![by["Suit"].clone()]);
    note_loaded(&db.lock().unwrap(), "zzz");
    assert!(still().is_empty());
}

#[test]
fn a_skin_that_joins_on_standby_is_off_in_the_profile_too() {
    let t = Tree::new("standby-profile");
    t.add("Ellen Joe/First", &draws("0011aabb"));
    let db = t.db();
    let by = t.live(&db);
    let first = by["First"].clone();
    let home = crate::profiles::list(&db.lock().unwrap(), "zzz").unwrap()[0].id;
    // two more arrive with their folders on, as an install or another program leaves them, and change the same parts:
    // they join on standby
    t.add("Ellen Joe/Second", &draws("0011aabb"));
    t.add("Ellen Joe/Third", &draws("0011aabb"));
    let list = library::scan(&db, "zzz").unwrap();
    let id = |n: &str| list.iter().find(|m| m.name == n).unwrap().id.clone();
    let (second, third) = (id("Second"), id("Third"));
    let only_first = |why: &str| {
        assert!(row(&db, &first).enabled && !row(&db, &second).enabled && !row(&db, &third).enabled, "{why}");
        assert_eq!(crate::profiles::members(&db.lock().unwrap(), home).unwrap(), vec![first.clone()], "{why}");
    };
    only_first("after they joined");
    // away and back turns on what was on, nothing else
    let other = crate::profiles::create(&db.lock().unwrap(), "zzz", "Bare", Some(home)).unwrap().id;
    crate::profiles::set_mods(&db.lock().unwrap(), other, std::slice::from_ref(&first), false).unwrap();
    crate::profiles::activate(&db.lock().unwrap(), other).unwrap();
    assert!(!row(&db, &first).enabled && !row(&db, &second).enabled && !row(&db, &third).enabled);
    crate::profiles::activate(&db.lock().unwrap(), home).unwrap();
    only_first("after switching away and back");
}

#[test]
fn a_library_the_live_mods_use_stays_on_in_every_profile() {
    let t = Tree::new("library-stays");
    t.add("Ellen Joe/First", &format!("{}run = CommandList\\RabbitFX\\SetTextures\n", draws("0011aabb")));
    t.add("others/RabbitFX", "namespace = RabbitFX\n[CommandListSetTextures]\nps-t18 = ResourceMask\n[ResourceMask]\n");
    // a plain screen change nobody else uses
    t.add("others/Screen", "namespace = MyScreen\n[TextureOverrideScreen]\nhash = 11112222\nps-t0 = ResourceScreen\n[ResourceScreen]\n");
    let db = t.db();
    t.live(&db);
    let list = library::list(&db.lock().unwrap(), "zzz").unwrap();
    let id = |n: &str| list.iter().find(|m| m.name == n).unwrap().id.clone();
    let (first, rabbit, screen) = (id("First"), id("RabbitFX"), id("Screen"));
    let d = db.lock().unwrap();
    crate::live::remove(&d, "zzz", std::slice::from_ref(&screen)).unwrap();
    let before = crate::profiles::create(&d, "zzz", "From before the library", None).unwrap().id;
    crate::profiles::set_mods(&d, before, &[first.clone(), rabbit.clone(), screen.clone()], false).unwrap();
    drop(d);
    game_starts(&db);
    let r = crate::profiles::activate(&db.lock().unwrap(), before).unwrap();
    assert!(row(&db, &rabbit).enabled, "the skins that stay loaded still call it");
    assert!(!row(&db, &first).enabled && !row(&db, &screen).enabled);
    // the reload that is left has its reason, and the library isn't it
    assert!(r.change.notes.iter().any(|n| n == "The game reloads once for Screen, which can't switch while you play"), "{:?}", r.change.notes);
    assert!(!r.change.changed.iter().any(|m| m.id == rabbit));
    // and the profile says why
    let stays = |id: i64| crate::profiles::stays_on(&db, id).unwrap().into_iter().map(|s| (s.name, s.used_by)).collect::<Vec<_>>();
    assert_eq!(stays(before), vec![("RabbitFX".to_string(), 1)]);

    // turned off by the player while a skin that is on uses it: that is their choice, here and after a switch
    let d = db.lock().unwrap();
    library::set_enabled(&d, "zzz", std::slice::from_ref(&first), true).unwrap();
    library::set_enabled(&d, "zzz", std::slice::from_ref(&rabbit), false).unwrap();
    let other = crate::profiles::create(&d, "zzz", "With it", None).unwrap().id;
    crate::profiles::set_mods(&d, other, std::slice::from_ref(&rabbit), true).unwrap();
    crate::profiles::activate(&d, other).unwrap();
    drop(d);
    assert!(row(&db, &rabbit).enabled && !stays(other).is_empty());
    crate::profiles::activate(&db.lock().unwrap(), before).unwrap();
    assert!(!row(&db, &rabbit).enabled, "off here, since the player turned it off here");
    assert!(stays(before).is_empty() && !stays(other).is_empty());
    // on again by hand: it stays like in any other profile
    library::set_enabled(&db.lock().unwrap(), "zzz", std::slice::from_ref(&rabbit), true).unwrap();
    assert_eq!(stays(before).len(), 1);
}

#[test]
fn switching_in_game_keeps_what_was_on_together_on() {
    let t = Tree::new("all-on-together");
    // three forms of a character with models of their own, a second skin for the first form that was on too, one that was off
    for (n, h) in [("Eldreda", "00aa0001"), ("Lindverne", "00aa0002"), ("Dracaene", "00aa0003"), ("Other Eldreda", "00aa0001"), ("DISABLED Spare", "00aa0002")] {
        t.add(&format!("Belle/{n}"), &draws(h));
    }
    // a body and a face of another
    t.add("Jane Doe/Body", &draws("00bb0001"));
    t.add("Jane Doe/Face", &draws("00bb0002"));
    let db = t.db();
    let list = library::scan(&db, "zzz").unwrap();
    let names = |db: &Shared| { let mut v: Vec<String> = library::list(&db.lock().unwrap(), "zzz").unwrap().into_iter().filter(|m| m.enabled).map(|m| m.name).collect(); v.sort(); v };
    let before = names(&db);
    assert_eq!(before.len(), 6);
    let change = set_all(&db.lock().unwrap(), "zzz", true).unwrap();
    let on = names(&db);
    // of the two that change the same parts one shows, as in the game before, and the change says so
    assert_eq!(on.len(), 5, "{on:?}");
    assert_eq!(change.replaced.len(), 1);
    let gone = change.replaced[0].name.clone();
    assert!(["Eldreda", "Other Eldreda"].contains(&gone.as_str()) && !on.contains(&gone) && on.contains(&change.replaced[0].by));
    assert!(on.iter().all(|n| before.contains(n)));
    // the profile in use has the same
    let d = db.lock().unwrap();
    let home = crate::profiles::list(&d, "zzz").unwrap()[0].id;
    let mut members: Vec<String> = crate::profiles::members(&d, home).unwrap().into_iter().map(|i| list.iter().find(|m| m.id == i).unwrap().name.clone()).collect();
    members.sort();
    assert_eq!(members, on);
    // and all of them switch in game
    let live = groups_by_mod(&d, "zzz");
    assert!(list.iter().all(|m| live.contains_key(&m.id)));
}

#[test]
fn a_part_turned_off_loses_its_gate_too_when_switching_goes_off() {
    let t = Tree::new("part-off");
    t.add("Ellen Joe/Maid", &draws("0011aabb"));
    let hair = t.mods.join("Ellen Joe").join("Maid").join("hair.ini");
    std::fs::write(&hair, draws("0022aabb")).unwrap();
    let db = t.db();
    t.live(&db);
    assert!(std::fs::read_to_string(&hair).unwrap().contains(BEGIN));
    let off = hair.with_file_name("DISABLED_hair.ini");
    std::fs::rename(&hair, &off).unwrap();
    set_all(&db.lock().unwrap(), "zzz", false).unwrap();
    assert_eq!(std::fs::read_to_string(&off).unwrap(), draws("0022aabb"), "on again, it has to show");
}

#[test]
fn a_save_before_the_game_heard_the_keys_undoes_no_pick() {
    let t = Tree::new("arriving");
    for s in ["Maid", "Bunny"] { t.add(&format!("Ellen Joe/{s}"), DRAWS); }
    let db = t.db();
    let by = t.live(&db);
    game_starts(&db);
    let (group, was) = { let s = load(&db.lock().unwrap(), "zzz"); (s.groups[0].n, s.groups[0].active) };
    let other = if showing(&db, &by["Maid"]) { "Bunny" } else { "Maid" };
    library::set_enabled(&db.lock().unwrap(), "zzz", std::slice::from_ref(&by[other]), true).unwrap();
    flush_sends(&db);
    // the game stood still and missed the keys, then saved something else: the group still has the old value
    let save = |slot: u32, picked: u32| {
        let ini = t.root.join("ZZMI").join("d3dx_user.ini");
        std::fs::write(&ini, format!("[Constants]\n$\\gachamod\\live\\g{group} = {slot}\n$\\gachamod\\live\\told = 3\n$\\gachamod\\live\\pick{group} = {picked}\n")).unwrap();
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
        std::fs::File::options().write(true).open(&ini).unwrap().set_modified(later).unwrap();
    };
    let id = wait_for("zzz", &[(group, 0)]);
    save(was, 0);
    load_synced(&db.lock().unwrap(), "zzz");
    let after_wait = showing(&db, &by[other]);
    arriving(|l| l.retain(|a| a.2 != id));
    assert!(after_wait, "the app forgot the pick on its own");
    // with the time for the answer over, the old value says the keys were lost: they go in again
    save(was, 0);
    load_synced(&db.lock().unwrap(), "zzz");
    assert!(showing(&db, &by[other]));
    let slot = load(&db.lock().unwrap(), "zzz").groups[0].active;
    assert_eq!(picks_sent(&db), vec![(group, slot)]);
    // the same value with a pick counted in the game's own menu is the player's
    save(was, 1);
    load_synced(&db.lock().unwrap(), "zzz");
    assert!(!showing(&db, &by[other]));
}

// ── profiles keep what the player put in them ──

/// How many random evenings the test below plays (the ignored one plays 200).
const ROUNDS: u64 = 12;

/// A game beside the app that hears keys late or never, saves at any moment, reloads, closes and starts again.
#[derive(Default)]
struct Played {
    g: BTreeMap<u32, u32>, picks: BTreeMap<u32, u32>, asked: u32,
    /// Each mod's one toggle, by the path the game saves it under.
    hats: BTreeMap<String, u32>,
    /// Picks made in its own menu since it last saved, which gachamod can't know of yet.
    unsaved: BTreeMap<u32, u32>,
    /// It hasn't saved since the last profile switch.
    settles: bool,
}

impl Played {
    fn save(&self, t: &Tree) {
        std::thread::sleep(std::time::Duration::from_millis(3));
        let mut text = format!("[Constants]\n$\\gachamod\\live\\asked = {}\n", self.asked);
        for (g, s) in &self.g { text.push_str(&format!("$\\gachamod\\live\\g{g} = {s}\n")); }
        for (g, n) in &self.picks { text.push_str(&format!("$\\gachamod\\live\\pick{g} = {n}\n")); }
        for (m, v) in &self.hats { text.push_str(&format!("$\\mods\\{m}\\mod.ini\\hat = {v}\n")); }
        std::fs::write(t.root.join("ZZMI").join("d3dx_user.ini"), text).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
    /// The game starts with what is in the file. A group without a line shows what live.ini starts it with.
    fn load(&mut self, t: &Tree) {
        let imp = t.root.join("ZZMI");
        (self.g, self.picks, self.asked) = (BTreeMap::new(), BTreeMap::new(), 0);
        for (k, v) in crate::ini::user_values(&imp, "gachamod\\live\\") {
            let Ok(v) = v.parse::<f64>() else { continue };
            if let Some(g) = k.strip_prefix("pick").and_then(|n| n.parse().ok()) { self.picks.insert(g, v as u32); }
            else if let Some(g) = k.strip_prefix('g').and_then(|n| n.parse().ok()) { self.g.insert(g, v as u32); }
            else if k == "asked" { self.asked = v as u32; }
        }
        self.hats = crate::ini::user_values(&imp, "mods\\").into_iter().filter_map(|(k, v)| Some((k.strip_suffix("\\mod.ini\\hat")?.to_string(), v.parse::<f64>().ok()? as u32))).collect();
    }
    /// The game takes what live.ini asks for.
    fn reload(&mut self, db: &Shared) {
        let s = load(&db.lock().unwrap(), "zzz");
        if s.waiting.is_empty() { return; }
        for g in s.groups.iter().filter(|g| s.waiting.contains(&g.n)) { self.g.insert(g.n, g.active); }
        self.asked = s.ask;
    }
}

#[test]
fn a_pick_from_before_a_switch_is_in_no_profile_after_it() {
    // B shows another skin of the character than A did, or the same one
    for same in [false, true] {
        let t = Tree::new("before-switch");
        for m in ["Maid", "Bunny", "Shark"] { t.add(&format!("Ellen Joe/{m}"), DRAWS); }
        let db = t.db();
        let by = t.live(&db);
        library::set_enabled(&db.lock().unwrap(), "zzz", &[by["Maid"].clone()], true).unwrap();
        let (a, b) = {
            let d = db.lock().unwrap();
            let a = crate::profiles::list(&d, "zzz").unwrap()[0].id;
            let b = crate::profiles::create(&d, "zzz", "B", Some(a)).unwrap().id;
            if !same {
                crate::profiles::set_mods(&d, b, &[by["Maid"].clone()], false).unwrap();
                crate::profiles::set_mods(&d, b, &[by["Bunny"].clone()], true).unwrap();
            }
            (a, b)
        };
        let (group, maid) = slot_of(&load(&db.lock().unwrap(), "zzz"), &by["Maid"]).unwrap();
        let shark = slot_of(&load(&db.lock().unwrap(), "zzz"), &by["Shark"]).unwrap().1;
        game_starts(&db);
        let mut game = Played { g: BTreeMap::from([(group, maid)]), ..Default::default() };
        game.save(&t);
        follow_game(&db.lock().unwrap(), "zzz");
        // Shark in the game's menu, which it hasn't saved; then B in gachamod, and the keys are lost
        game.g.insert(group, shark);
        game.picks.insert(group, 1);
        crate::profiles::activate(&db.lock().unwrap(), b).unwrap();
        flush_sends(&db);
        let want = if same { "Maid" } else { "Bunny" };
        for _ in 0..2 {
            game.save(&t);
            follow_game(&db.lock().unwrap(), "zzz");
            assert!(showing(&db, &by[want]), "older than the switch");
        }
        let on = |id: i64| crate::profiles::members(&db.lock().unwrap(), id).unwrap();
        assert_eq!((on(a), on(b)), (vec![by["Maid"].clone()], vec![by[want].clone()]));
        assert!(picks_sent(&db).iter().any(|p| p.0 == group), "and the game is told again");
        // the next one is the player's
        game.g.insert(group, shark);
        game.picks.insert(group, 2);
        game.save(&t);
        follow_game(&db.lock().unwrap(), "zzz");
        assert_eq!((on(a), on(b)), (vec![by["Maid"].clone()], vec![by["Shark"].clone()]));
    }
}

#[test]
fn reading_often_sends_a_lost_pick_again_once_a_save() {
    let t = Tree::new("resend");
    for m in ["Maid", "Bunny"] { t.add(&format!("Ellen Joe/{m}"), DRAWS); }
    let db = t.db();
    let by = t.live(&db);
    library::set_enabled(&db.lock().unwrap(), "zzz", &[by["Maid"].clone()], true).unwrap();
    let (group, maid) = slot_of(&load(&db.lock().unwrap(), "zzz"), &by["Maid"]).unwrap();
    game_starts(&db);
    let game = Played { g: BTreeMap::from([(group, maid)]), ..Default::default() };
    library::set_enabled(&db.lock().unwrap(), "zzz", &[by["Bunny"].clone()], true).unwrap();
    flush_sends(&db);
    for round in 1..=AGAIN {
        game.save(&t);
        for _ in 0..50 { let _ = info(&db.lock().unwrap(), "zzz"); }
        assert_eq!(resent(|l| l.iter().map(|e| e.3).collect::<Vec<_>>()), vec![round]);
        assert_eq!(picks_sent(&db).len(), 1);
        // the keys are in, and nothing new is saved yet
        for _ in 0..50 { let _ = info(&db.lock().unwrap(), "zzz"); }
        assert!(picks_sent(&db).is_empty());
    }
    // lost once more: it waits for the next load, and its character says so
    game.save(&t);
    let g = info(&db.lock().unwrap(), "zzz").unwrap().groups.remove(0);
    assert!(g.waiting && showing(&db, &by["Bunny"]));
    assert!(picks_sent(&db).is_empty());
}

#[test]
fn profiles_stay_as_the_player_left_them_whatever_the_game_does() { evenings(1..=ROUNDS); }

#[test]
#[ignore]
fn profiles_stay_as_the_player_left_them_for_200_evenings() {
    // each thread has a game of its own
    std::thread::scope(|s| for i in 0..10 { s.spawn(move || evenings(1000 + i * 20..=1019 + i * 20)); });
}

fn evenings(seeds: std::ops::RangeInclusive<u64>) {
    for seed in seeds {
        let mut r = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut dice = move |n: u64| { r ^= r << 13; r ^= r >> 7; r ^= r << 17; r % n };
        let t = Tree::new("stress");
        let cast = [("Ellen Joe", ["Maid", "Bunny", "Shark"]), ("Jane Doe", ["Detective", "Casual", "Rat"]), ("Belle", ["Proxy", "Apron", "Coat"])];
        for (c, l) in cast { for m in l { t.add(&format!("{c}/{m}"), DRAWS); } }
        t.add("Others/Tweak", &draws("44556677"));
        let db = t.db();
        let by = t.live(&db);
        let name: HashMap<String, String> = by.iter().map(|(n, i)| (i.clone(), n.clone())).collect();
        let home = crate::profiles::list(&db.lock().unwrap(), "zzz").unwrap()[0].id;
        // (a game that keeps no options for each profile yet. `option_tests` has the other)
        options::SWAPS.with(|s| s.set(false));
        library::set_enabled(&db.lock().unwrap(), "zzz", &by.values().cloned().collect::<Vec<_>>(), false).unwrap();
        // what the player put in each profile
        type Set = std::collections::BTreeSet<String>;
        let mut mine: Vec<(i64, Set)> = vec![(home, Set::new())];
        for n in ["Two", "Three", "Four"] {
            let d = db.lock().unwrap();
            let id = crate::profiles::create(&d, "zzz", n, Some(home)).unwrap().id;
            let on: Set = cast.iter().filter_map(|(_, l)| Some(l.get(dice(4) as usize)?.to_string())).collect();
            crate::profiles::set_mods(&d, id, &on.iter().map(|m| by[m].clone()).collect::<Vec<_>>(), true).unwrap();
            mine.push((id, on));
        }
        let mates = |m: &str| cast.iter().find(|(_, l)| l.contains(&m)).map_or(Vec::new(), |(_, l)| l.iter().map(|s| s.to_string()).collect());
        let mut used = 0;
        let mut game = Played::default();
        let mut steps: Vec<String> = Vec::new();
        // every toggle gets a number of its own: the profile it was made in, and the mod
        let mut made: HashMap<u32, (i64, String)> = HashMap::new();
        // the value each profile has for each mod, as last seen
        let mut has: HashMap<(i64, String), u32> = HashMap::new();
        // toggles the profile in use has to have when it is left: made after the game's first save, and saved
        let (mut late, mut sure): (BTreeMap<String, u32>, BTreeMap<String, u32>) = Default::default();
        // toggles gachamod pressed since the last save, with their profile: a save after a switch gives them to it
        let mut pressed: BTreeMap<String, (i64, u32)> = BTreeMap::new();
        let path = |m: &str| cast.iter().find(|(_, l)| l.contains(&m)).map_or(format!("others\\{}", m.to_lowercase()), |(c, _)| format!("{}\\{}", c.to_lowercase(), m.to_lowercase()));
        game_starts(&db);
        for _ in 0..90 {
            let (mut saved, mut left, unsettled) = (false, None, game.settles);
            let lists = mine.clone();
            let on_its_way = |db: &Shared| { let s = load(&db.lock().unwrap(), "zzz"); let mut l = s.waiting; l.extend(sends(|q| q.iter().map(|e| e.1).collect::<Vec<_>>())); l };
            let before = on_its_way(&db);
            let all: Vec<&String> = by.keys().collect::<std::collections::BTreeSet<_>>().into_iter().collect();
            match dice(16) {
                // a toggle: by the player's own key, or from the menu over the game
                12..=15 => {
                    let on: Vec<&String> = mine[used].1.iter().collect();
                    if on.is_empty() { continue; }
                    let m = on[dice(on.len() as u64) as usize].clone();
                    let v = made.len() as u32 + 1;
                    made.insert(v, (mine[used].0, m.clone()));
                    game.hats.insert(path(&m), v);
                    let ours = dice(2) == 0;
                    std::thread::sleep(std::time::Duration::from_millis(2));
                    if ours { crate::profiles::note_press("zzz", &by[&m]); pressed.insert(m.clone(), (mine[used].0, v)); } else { pressed.remove(&m); }
                    std::thread::sleep(std::time::Duration::from_millis(2));
                    if !game.settles { late.insert(m.clone(), v); }
                    steps.push(format!("{m} toggled to {v}{}", if ours { " by gachamod" } else { "" }));
                }
                0..=2 => {
                    left = Some(mine[used].0);
                    used = dice(mine.len() as u64) as usize;
                    steps.push(format!("switch to {used}"));
                    crate::profiles::activate(&db.lock().unwrap(), mine[used].0).unwrap();
                    game.unsaved.clear();
                    game.settles = true;
                }
                3 => {
                    let m = all[dice(all.len() as u64) as usize].clone();
                    steps.push(format!("{m} on"));
                    library::set_enabled(&db.lock().unwrap(), "zzz", &[by[&m].clone()], true).unwrap();
                    for o in mates(&m) { mine[used].1.remove(&o); }
                    mine[used].1.insert(m);
                }
                4 => {
                    let m = all[dice(all.len() as u64) as usize].clone();
                    steps.push(format!("{m} off"));
                    library::set_enabled(&db.lock().unwrap(), "zzz", &[by[&m].clone()], false).unwrap();
                    mine[used].1.remove(&m);
                }
                // keys go in: each is heard, or lost
                5 | 6 => {
                    TEST_TAPS.with(|x| x.set(true));
                    let lost = dice(3);
                    for (g, s) in picks_sent(&db) { if g <= MAX_GROUPS && dice(3) >= lost { game.g.insert(g, s); } }
                    steps.push(format!("keys, {lost} in 3 lost"));
                }
                7 => {
                    TEST_TAPS.with(|x| x.set(false));
                    steps.push("keys don't reach the game".into());
                    flush_sends(&db);
                }
                8 => { steps.push("save".into()); game.save(&t); follow_game(&db.lock().unwrap(), "zzz"); saved = true; }
                // a pick in the menu the game draws, for a character with nothing on its way; the game saves it now or later
                9 => {
                    let s = load(&db.lock().unwrap(), "zzz");
                    let g = &s.groups[dice(s.groups.len() as u64) as usize];
                    if s.waiting.contains(&g.n) || sends(|q| q.iter().any(|e| e.1 == g.n)) { continue; }
                    let slot = g.slots.get(dice(g.slots.len() as u64 + 1) as usize).map_or(0, |s| s.slot);
                    game.g.insert(g.n, slot);
                    *game.picks.entry(g.n).or_default() += 1;
                    game.unsaved.insert(g.n, slot);
                    steps.push(format!("picked {slot} of {} in the game", g.character));
                    if dice(2) == 0 { game.save(&t); follow_game(&db.lock().unwrap(), "zzz"); saved = true; }
                }
                10 => { steps.push("reload".into()); game.reload(&db); game.save(&t); follow_game(&db.lock().unwrap(), "zzz"); saved = true; }
                _ => {
                    // gachamod starts again, or the game does
                    if dice(2) == 0 {
                        steps.push("gachamod starts again".into());
                        sends(|q| q.clear());
                        sent(|q| q.clear());
                        resent(|q| q.clear());
                        library::scan(&db, "zzz").unwrap();
                    } else {
                        // it saves as it closes, unless it crashed: then the picks and toggles since the last save are gone
                        saved = dice(3) != 0;
                        steps.push(format!("the game starts again{}", if saved { "" } else { " after a crash" }));
                        if saved { game.save(&t); } else { game.unsaved.clear(); late.clear(); pressed.clear(); }
                        crate::launch::TEST_RUNNING.with(|r| r.set(false));
                        library::game_closed(&db.lock().unwrap(), "zzz");
                        if !saved { game.settles = false; }
                        // it takes what live.ini asks for as it loads
                        let ask = load(&db.lock().unwrap(), "zzz").ask;
                        game.load(&t);
                        game.asked = ask;
                        game_starts(&db);
                    }
                }
            }
            // gachamod's own pick is newer than one the game hasn't saved
            let own = on_its_way(&db);
            game.unsaved.retain(|g, _| !before.contains(g) && (saved || !own.contains(g)));
            if saved {
                let picks = std::mem::take(&mut game.unsaved);
                if !std::mem::take(&mut game.settles) {
                    let s = load(&db.lock().unwrap(), "zzz");
                    for (n, slot) in picks {
                        let g = s.groups.iter().find(|g| g.n == n).unwrap();
                        for s in &g.slots { mine[used].1.remove(&name[&s.mod_id]); }
                        if let Some(s) = g.slots.iter().find(|s| s.slot == slot) { mine[used].1.insert(name[&s.mod_id].clone()); }
                    }
                }
            }
            // whose a pressed toggle is can't be told once the mod went on or off, or is on in a profile after that one
            let moved: Set = lists.iter().zip(&mine).flat_map(|(a, b)| a.1.symmetric_difference(&b.1).cloned().collect::<Vec<_>>()).collect();
            pressed.retain(|m, (p, _)| !moved.contains(m) && (mine[used].0 == *p || !mine[used].1.contains(m)));
            // option values: a profile only ever gets ones made in it, once it has any for the mod
            if saved { sure.append(&mut late); }
            let d = db.lock().unwrap();
            let hats: Vec<(i64, String, u32)> = {
                let mut st = d.conn.prepare("SELECT profile_id, mod_id, value FROM profile_vars WHERE var = 'hat'").unwrap();
                let v = st.query_map([], |r| Ok((r.get(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))).unwrap().map(|r| r.unwrap()).map(|(p, m, v)| (p, name[&m].clone(), v.parse::<f64>().unwrap() as u32)).collect();
                v
            };
            for (p, m, v) in &hats {
                let had = has.insert((*p, m.clone()), *v);
                assert!(had.is_none() || had == Some(*v) || made[v] == (*p, m.clone()), "profile {p} got {m} = {v}, made in {:?}, seed {seed}, after {steps:?}", made[v]);
            }
            let value = |p: i64, m: &str| has.get(&(p, m.to_string())).copied();
            if let Some(p) = left {
                for (m, v) in std::mem::take(&mut sure) { assert_eq!(value(p, &m), Some(v), "{m} was set in profile {p}, seed {seed}, after {steps:?}"); }
                late.clear();
            }
            if saved {
                for (m, (p, v)) in std::mem::take(&mut pressed) { if unsettled { assert_eq!(value(p, &m), Some(v), "{m} was pressed in profile {p}, seed {seed}, after {steps:?}"); } }
            }
            for (id, want) in &mine {
                let now: Set = crate::profiles::members(&d, *id).unwrap().iter().map(|i| name[i].clone()).collect();
                assert_eq!(now, *want, "profile {id} (in use: {}), seed {seed}, after {steps:?}", mine[used].0);
            }
            let on: Set = library::list(&d, "zzz").unwrap().into_iter().filter(|m| m.enabled).map(|m| m.name).collect();
            assert_eq!(on, mine[used].1, "the library, seed {seed}, after {steps:?}");
        }
        // left alone, the game ends up with the profile in use
        TEST_TAPS.with(|x| x.set(true));
        for _ in 0..4 {
            for (g, s) in picks_sent(&db) { game.g.insert(g, s); }
            game.reload(&db);
            game.save(&t);
            follow_game(&db.lock().unwrap(), "zzz");
        }
        for g in &load(&db.lock().unwrap(), "zzz").groups {
            assert!(game.g.get(&g.n).is_none_or(|s| *s == g.active), "{} shows {:?} instead of {}, seed {seed}, after {steps:?}", g.character, game.g.get(&g.n), g.active);
        }
    }
}

/// An ini that draws these meshes, each in a section of its own.
fn meshes(l: &[&str]) -> String { l.iter().enumerate().map(|(i, h)| format!("[TextureOverridePart{i}]\nhash = {h}\nib = ResourceIB\ndrawindexed = auto\n")).collect::<String>() + "[ResourceIB]\n" }

/// Vivian's skins as real ones draw her: a full one with weapons, a plain one, her official outfit, and only weapons.
const FULL: &[&str] = &["cd609d98", "c4eb6168", "14602a61", "39944f20", "1b843cb1", "7232ac6f", "28f8090e"];
const PLAIN: &[&str] = &["ef4a8bb6", "e7122fe8", "c4eb6168", "cd609d98"];
const OUTFIT: &[&str] = &["5b569848", "723bccec", "4108c0da", "3060793b"];
const WEAPONS: &[&str] = &["1b843cb1", "7232ac6f"];

fn vivian(tag: &str) -> (Tree, Shared) {
    let t = Tree::new(tag);
    let db = t.db();
    library::characters_sync(&db.lock().unwrap(), "zzz", &["Vivian Banshee", "Sunbringer"].map(|n| CharacterRef { name: n.into(), ..Default::default() })).unwrap();
    (t, db)
}

fn id_of(db: &Shared, name: &str) -> String { library::list(&db.lock().unwrap(), "zzz").unwrap().into_iter().find(|m| m.name == name).unwrap_or_else(|| panic!("no {name}")).id }
fn turn(db: &Shared, name: &str, on: bool) {
    let id = id_of(db, name);
    library::set_enabled(&db.lock().unwrap(), "zzz", &[id], on).unwrap();
}
fn group_of(db: &Shared, name: &str) -> u32 { let id = id_of(db, name); groups_by_mod(&db.lock().unwrap(), "zzz")[&id] }
fn on_now(db: &Shared) -> Vec<String> {
    let mut l: Vec<String> = library::list(&db.lock().unwrap(), "zzz").unwrap().into_iter().filter(|m| m.enabled).map(|m| m.name).collect();
    l.sort();
    l
}

#[test]
fn a_new_skin_joins_its_page_whatever_else_the_one_showing_has() {
    let (t, db) = vivian("page");
    t.add("Vivian Banshee/Gothic", &meshes(FULL));
    t.live(&db);
    turn(&db, "Gothic", true);
    // installed while Gothic shows, as they come: with their folders on
    t.add("Vivian Banshee/Rice", &meshes(PLAIN));
    t.add("Vivian Banshee/Shore", &meshes(OUTFIT));
    t.add("Vivian Banshee/Umbrella", &meshes(WEAPONS));
    library::scan(&db, "zzz").unwrap();
    let live = groups_by_mod(&db.lock().unwrap(), "zzz");
    let page = page_of(&load(&db.lock().unwrap(), "zzz"), "Vivian Banshee").unwrap();
    for n in ["Gothic", "Rice"] { assert_eq!(live[&id_of(&db, n)], page, "{n}"); }
    for n in ["Umbrella", "Shore"] { assert!(live[&id_of(&db, n)] != page, "{n} goes along"); }
    assert_eq!(on_now(&db), ["Gothic", "Shore", "Umbrella"], "Shore is for her official outfit");
    // clicking another skin takes Gothic's place, and leaves the umbrella and the outfit's
    turn(&db, "Rice", true);
    assert_eq!(on_now(&db), ["Rice", "Shore", "Umbrella"]);
}

/// The owner, 2026-12-27: two looks of one mod in two files, and only the skin's worked.
#[test]
fn each_look_keeps_the_mod_that_is_on_for_it() {
    let (t, db) = vivian("looks");
    t.add("Vivian Banshee/Gothic", &meshes(FULL));
    t.add("Vivian Banshee/Rice", &meshes(PLAIN));
    t.add("Vivian Banshee/Shore", &meshes(OUTFIT));
    t.add("Vivian Banshee/Beach", &meshes(&["723bccec", "3060793b"]));
    t.live(&db);
    for n in ["Gothic", "Shore"] { turn(&db, n, true); }
    assert_eq!(on_now(&db), ["Gothic", "Shore"]);
    let place = |n: &str| {
        let d = db.lock().unwrap();
        let id = id_of_in(&d, n);
        load(&d, "zzz").groups.iter().find_map(|g| g.slots.iter().find(|s| s.mod_id == id).map(|s| (g.n, s.slot))).unwrap()
    };
    let pick_it = |n: &str| { let (g, s) = place(n); pick(&db.lock().unwrap(), "zzz", g, s).unwrap(); };
    pick_it("Rice");
    assert_eq!(on_now(&db), ["Rice", "Shore"]);
    // another one for the same outfit takes that one's place only
    pick_it("Beach");
    assert_eq!(on_now(&db), ["Beach", "Rice"]);
}

/// A library from before filed them on one page. They come apart with the game closed, and nothing goes on or off.
#[test]
fn an_outfit_on_the_page_moves_beside_it() {
    let (t, db) = vivian("apart");
    t.add("Vivian Banshee/Gothic", &meshes(FULL));
    t.add("Vivian Banshee/Shore", &meshes(OUTFIT));
    t.live(&db);
    turn(&db, "Gothic", true);
    {
        let d = db.lock().unwrap();
        let mut store = load(&d, "zzz");
        let shore = id_of_in(&d, "Shore");
        for g in &mut store.groups { g.slots.retain(|s| s.mod_id != shore); }
        store.groups.retain(|g| !g.slots.is_empty());
        let page = page_of(&store, "Vivian Banshee").unwrap();
        let g = store.groups.iter_mut().find(|g| g.n == page).unwrap();
        g.slots.push(SlotRec { slot: 40, mod_id: shore });
        g.next = 41;
        save(&d, "zzz", &store).unwrap();
        regate(&d, "zzz");
    }
    let before = on_now(&db);
    assert!(settle(&db.lock().unwrap(), "zzz"));
    let page = page_of(&load(&db.lock().unwrap(), "zzz"), "Vivian Banshee").unwrap();
    assert!(group_of(&db, "Gothic") == page && group_of(&db, "Shore") != page);
    assert_eq!(on_now(&db), before);
    assert!(!settle(&db.lock().unwrap(), "zzz"), "once");
}

/// With mods for the outfit alone, they are her page.
#[test]
fn mods_for_an_outfit_alone_are_the_page() {
    let (t, db) = vivian("alone");
    t.add("Vivian Banshee/Shore", &meshes(OUTFIT));
    t.add("Vivian Banshee/Beach", &meshes(&["723bccec", "3060793b"]));
    t.live(&db);
    turn(&db, "Shore", true);
    let page = page_of(&load(&db.lock().unwrap(), "zzz"), "Vivian Banshee").unwrap();
    for n in ["Shore", "Beach"] { assert_eq!(group_of(&db, n), page, "{n}"); }
    turn(&db, "Beach", true);
    assert_eq!(on_now(&db), ["Beach"]);
}

#[test]
fn skins_filed_beside_their_page_move_there_and_nothing_goes_on_or_off() {
    let (t, db) = vivian("regroup");
    t.add("Vivian Banshee/Gothic", &meshes(FULL));
    t.add("Vivian Banshee/Rice", &meshes(PLAIN));
    t.add("Vivian Banshee/Umbrella", &meshes(WEAPONS));
    t.add("Sunbringer/Day", &meshes(&["72328ad0", "31c1e79c"]));
    t.add("Sunbringer/Lind", &meshes(&["8688f9f0", "66e6b18b", "c0975bbf"]));
    t.live(&db);
    for n in ["Gothic", "Day", "Lind"] { turn(&db, n, true); }
    // as the version before filed them: Rice beside the page, and Lindverne on it, showing
    {
        let d = db.lock().unwrap();
        let mut store = load(&d, "zzz");
        let (rice, lind) = (id_of_in(&d, "Rice"), id_of_in(&d, "Lind"));
        for g in &mut store.groups { g.slots.retain(|s| s.mod_id != rice && s.mod_id != lind); }
        let page = page_of(&store, "Sunbringer").unwrap();
        store.groups.retain(|g| !g.slots.is_empty());
        store.groups.push(GroupRec { n: 90, character: "Rice".into(), active: 0, next: 2, slots: vec![SlotRec { slot: 1, mod_id: rice }], solo: true });
        let g = store.groups.iter_mut().find(|g| g.n == page).unwrap();
        (g.active, g.next) = (30, 31);
        g.slots.push(SlotRec { slot: 30, mod_id: lind });
        save(&d, "zzz", &store).unwrap();
        let (n, s) = (page, store.groups.iter().find(|g| g.n == page).unwrap().clone());
        sync_rows(&d, "zzz", &store, &HashSet::from([n, 90]));
        assert_eq!(s.active, 30);
        regate(&d, "zzz");
    }
    let before = on_now(&db);
    let profile = || { let d = db.lock().unwrap(); let p = crate::profiles::list(&d, "zzz").unwrap()[0].id; let mut l = crate::profiles::members(&d, p).unwrap(); l.sort(); l };
    let listed = profile();
    // not while the game runs
    crate::launch::TEST_RUNNING.with(|r| r.set(true));
    settle(&db.lock().unwrap(), "zzz");
    assert_eq!(group_of(&db, "Rice"), 90);
    crate::launch::TEST_RUNNING.with(|r| r.set(false));
    assert!(settle(&db.lock().unwrap(), "zzz"));
    let (live, store) = { let d = db.lock().unwrap(); (groups_by_mod(&d, "zzz"), load(&d, "zzz")) };
    assert_eq!(live[&id_of(&db, "Rice")], page_of(&store, "Vivian Banshee").unwrap());
    let lind = store.groups.iter().find(|g| g.n == live[&id_of(&db, "Lind")]).unwrap();
    assert!(lind.solo && lind.active == lind.slots[0].slot, "it still shows, in a group of its own");
    assert_eq!((on_now(&db), profile()), (before, listed));
    assert!(!settle(&db.lock().unwrap(), "zzz"), "once");
    // each gate names the group its mod is in now
    for n in ["Rice", "Lind", "Gothic", "Day", "Umbrella"] {
        let m = row(&db, &id_of(&db, n));
        let ini = std::fs::read_to_string(Path::new(&m.path).join("mod.ini")).unwrap().to_lowercase();
        assert!(ini.contains(&format!("{} == ", var_name(live[&m.id]).to_lowercase())), "{n}: {ini}");
    }
}

fn id_of_in(d: &Db, name: &str) -> String { library::list(d, "zzz").unwrap().into_iter().find(|m| m.name == name).unwrap().id }

#[test]
fn a_pick_leaves_other_forms_and_takes_what_dresses_the_same_body() {
    let (t, db) = vivian("pickform");
    t.add("Sunbringer/Day", &meshes(&["72328ad0", "31c1e79c"]));
    t.add("Sunbringer/Black dress", &meshes(&["72328ad0"]));
    t.add("Sunbringer/Lind", &meshes(&["8688f9f0", "66e6b18b", "c0975bbf"]));
    t.add("Sunbringer/Drac", &meshes(&["2a724faf", "8242fef3"]));
    t.add("Sunbringer/Both", &meshes(&["72328ad0", "0781b6ee", "8688f9f0", "66e6b18b"]));
    t.live(&db);
    for n in ["Day", "Lind", "Drac"] { turn(&db, n, true); }
    assert_eq!(on_now(&db), ["Day", "Drac", "Lind"]);
    let place = |n: &str| {
        let d = db.lock().unwrap();
        let id = id_of_in(&d, n);
        load(&d, "zzz").groups.iter().find_map(|g| g.slots.iter().find(|s| s.mod_id == id).map(|s| (g.n, s.slot))).unwrap()
    };
    let pick_it = |n: &str| { let (g, s) = place(n); pick(&db.lock().unwrap(), "zzz", g, s).unwrap(); };
    pick_it("Black dress");
    assert_eq!(on_now(&db), ["Black dress", "Drac", "Lind"]);
    // one that dresses two of them takes both places
    pick_it("Both");
    assert_eq!(on_now(&db), ["Both", "Drac"]);
    pick_it("Lind");
    assert_eq!(on_now(&db), ["Drac", "Lind"], "she can't wear both");
    // "alone" follows the same rule
    let day = id_of(&db, "Day");
    library::set_enabled_with(&db.lock().unwrap(), "zzz", &[day], true, Some(true)).unwrap();
    assert_eq!(on_now(&db), ["Day", "Drac", "Lind"]);
}

#[test]
fn picking_none_leaves_nothing_of_the_skin() {
    let (t, db) = vivian("none");
    t.add("Vivian Banshee/Gothic", &meshes(FULL));
    t.add("Vivian Banshee/Rice", &meshes(PLAIN));
    t.add("Vivian Banshee/Veil", &meshes(&["aaaa0009"]));
    t.live(&db);
    let ids = ["Gothic", "Veil"].map(|n| id_of(&db, n));
    library::update_meta(&db.lock().unwrap(), "zzz", &ids[1], &MetaPatch { parent: Some(ids[0].clone()), ..Default::default() }).unwrap();
    library::scan(&db, "zzz").unwrap();
    library::set_enabled(&db.lock().unwrap(), "zzz", &ids, true).unwrap();
    assert_eq!(on_now(&db), ["Gothic", "Veil"]);
    let page = page_of(&load(&db.lock().unwrap(), "zzz"), "Vivian Banshee").unwrap();
    pick(&db.lock().unwrap(), "zzz", page, 0).unwrap();
    assert!(on_now(&db).is_empty(), "{:?}", on_now(&db));
    // on again brings what belongs to it
    let slot = load(&db.lock().unwrap(), "zzz").groups.iter().find(|g| g.n == page).unwrap().slots.iter().find(|s| s.mod_id == ids[0]).unwrap().slot;
    pick(&db.lock().unwrap(), "zzz", page, slot).unwrap();
    assert!(showing(&db, &ids[0]));
}

#[test]
fn a_skin_put_on_over_another_stays_there_in_its_profile() {
    let (t, db) = vivian("over");
    t.add("Vivian Banshee/Gothic", &meshes(FULL));
    t.add("Vivian Banshee/Rice", &meshes(PLAIN));
    t.live(&db);
    let rice = id_of(&db, "Rice");
    turn(&db, "Gothic", true);
    // Shift: on next to it, whatever the two change
    library::set_enabled_with(&db.lock().unwrap(), "zzz", &[rice.clone()], true, Some(false)).unwrap();
    assert_eq!(on_now(&db), ["Gothic", "Rice"]);
    let page = page_of(&load(&db.lock().unwrap(), "zzz"), "Vivian Banshee").unwrap();
    assert!(!settle(&db.lock().unwrap(), "zzz") && groups_by_mod(&db.lock().unwrap(), "zzz")[&rice] != page);
    let (home, bare) = {
        let d = db.lock().unwrap();
        let home = crate::profiles::list(&d, "zzz").unwrap()[0].id;
        let bare = crate::profiles::create(&d, "zzz", "Bare", Some(home)).unwrap().id;
        crate::profiles::set_mods(&d, bare, &[id_of_in(&d, "Gothic"), rice.clone()], false).unwrap();
        (home, bare)
    };
    // away, a start of gachamod with the game closed, and back
    crate::profiles::activate(&db.lock().unwrap(), bare).unwrap();
    assert!(on_now(&db).is_empty());
    settle(&db.lock().unwrap(), "zzz");
    crate::profiles::activate(&db.lock().unwrap(), home).unwrap();
    assert_eq!(on_now(&db), ["Gothic", "Rice"]);
    // one that goes with a part on the page (gloves) stays beside it too, though they share nothing
    t.add("Sunbringer/Gloves", &meshes(&["66e6b18b"]));
    t.add("Sunbringer/Dress", &meshes(&["72328ad0", "31c1e79c"]));
    crate::library::scan(&db, "zzz").unwrap();
    for n in ["Gloves", "Dress"] { turn(&db, n, false); }
    for n in ["Gloves", "Dress"] { turn(&db, n, true); }
    assert!(group_of(&db, "Gloves") != group_of(&db, "Dress"));
    crate::profiles::activate(&db.lock().unwrap(), bare).unwrap();
    settle(&db.lock().unwrap(), "zzz");
    crate::profiles::activate(&db.lock().unwrap(), home).unwrap();
    assert_eq!(on_now(&db), ["Dress", "Gloves", "Gothic", "Rice"]);
    // off in every profile: one of her skins again
    library::set_enabled(&db.lock().unwrap(), "zzz", &[rice.clone()], false).unwrap();
    settle(&db.lock().unwrap(), "zzz");
    assert_eq!(groups_by_mod(&db.lock().unwrap(), "zzz")[&rice], page);
}

#[test]
fn a_profile_that_lists_two_skins_of_one_page_keeps_both() {
    let t = Tree::new("two-listed");
    for m in ["Maid", "Bunny"] { t.add(&format!("Ellen Joe/{m}"), DRAWS); }
    let db = t.db();
    let by = t.live(&db);
    let d = db.lock().unwrap();
    let home = crate::profiles::list(&d, "zzz").unwrap()[0].id;
    let other = crate::profiles::create(&d, "zzz", "Both", Some(home)).unwrap().id;
    let both: Vec<String> = by.values().cloned().collect();
    crate::profiles::set_mods(&d, other, &both, true).unwrap();
    // the game shows one of them; the list is the player's
    for id in [other, home, other, home] { crate::profiles::activate(&d, id).unwrap(); }
    assert_eq!(crate::profiles::members(&d, other).unwrap().len(), 2);
}

/// A folder another program holds open: the mod can't go on or off, and the profile still says what the player wants.
#[cfg(windows)]
#[test]
fn a_mod_that_cant_be_switched_keeps_its_place_in_the_list() {
    let t = Tree::new("held-list");
    t.add("Others/Tweak", &draws("44556677"));
    t.add("Others/Other", &draws("55667788"));
    let db = t.db();
    let by: HashMap<String, String> = library::scan(&db, "zzz").unwrap().into_iter().map(|m| (m.name, m.id)).collect();
    let d = db.lock().unwrap();
    let home = crate::profiles::list(&d, "zzz").unwrap()[0].id;
    let bare = crate::profiles::create(&d, "zzz", "Bare", Some(home)).unwrap().id;
    crate::profiles::set_mods(&d, bare, &[by["Tweak"].clone(), by["Other"].clone()], false).unwrap();
    let held = std::fs::File::open(t.mods.join("Others").join("Tweak").join("mod.ini")).unwrap();
    crate::profiles::activate(&d, bare).unwrap();
    assert!(library::get(&d, "zzz", &by["Tweak"]).unwrap().enabled, "it couldn't go off");
    drop(held);
    crate::profiles::activate(&d, home).unwrap();
    assert!(crate::profiles::members(&d, bare).unwrap().is_empty(), "Bare still has nothing on");
    crate::profiles::activate(&d, bare).unwrap();
    assert!(!library::get(&d, "zzz", &by["Tweak"]).unwrap().enabled);
}

// ── a whole profile as one message ──

/// Six characters with two skins each, and two profiles that show other skins of every one.
fn six(tag: &str) -> (Tree, Shared, i64, i64) {
    let t = Tree::new(tag);
    let cast = ["Ellen Joe", "Jane Doe", "Belle", "Nicole Demara", "Anby Demara", "Zhu Yuan"];
    for c in cast { for s in ["Day", "Night"] { t.add(&format!("{c}/{c} {s}"), DRAWS); } }
    let db = t.db();
    library::characters_sync(&db.lock().unwrap(), "zzz", &cast.map(|n| CharacterRef { name: n.into(), ..Default::default() })).unwrap();
    let by = t.live(&db);
    let of = |s: &str| cast.iter().map(|c| by[&format!("{c} {s}")].clone()).collect::<Vec<_>>();
    let (day, night) = {
        let d = db.lock().unwrap();
        library::set_enabled(&d, "zzz", &of("Day"), true).unwrap();
        let day = crate::profiles::list(&d, "zzz").unwrap()[0].id;
        let night = crate::profiles::create(&d, "zzz", "Night", Some(day)).unwrap().id;
        crate::profiles::set_mods(&d, night, &of("Day"), false).unwrap();
        crate::profiles::set_mods(&d, night, &of("Night"), true).unwrap();
        menu_sync(&d, "zzz");
        (day, night)
    };
    (t, db, day, night)
}

/// How many messages a switch to this profile takes. (The keys count themselves for the bar; one alone needs no number.)
fn messages(db: &Shared, profile: i64) -> usize {
    crate::profiles::activate(&db.lock().unwrap(), profile).unwrap();
    crate::progress::counted(|| flush_sends(db)).1.max(1)
}

fn lists_there(t: &Tree) -> menu::Lists { menu::listed_profiles(&std::fs::read_to_string(t.mods.join(DIR).join("live.ini")).unwrap()) }
fn lists_known() -> menu::Lists { in_game_now(|l| l.iter().find(|s| s.game == "zzz").map(|s| s.config.lists.clone()).unwrap_or_default()) }

/// The game saves the number of the lists it has.
fn says(t: &Tree, number: u32) {
    std::thread::sleep(std::time::Duration::from_millis(5));
    std::fs::write(t.root.join("ZZMI").join("d3dx_user.ini"), format!("[Constants]\n$\\gachamod\\live\\list = {number}\n")).unwrap();
}

/// gachamod starts again beside the game, which has been running since `started`.
fn restarts(db: &Shared, started: std::time::SystemTime) {
    in_game_now(|l| l.clear());
    let d = db.lock().unwrap();
    let config = config_loaded(&d, "zzz", Some(started));
    note_loaded_as(&d, "zzz", config);
}

#[test]
fn a_switch_is_one_message_also_after_gachamod_started_again() {
    let (t, db, day, night) = six("one-message");
    let started = std::time::SystemTime::now();
    std::thread::sleep(std::time::Duration::from_millis(20));
    game_starts(&db);
    let loaded = lists_there(&t);
    assert!(loaded.number > 0 && loaded.of.len() == 2);
    says(&t, loaded.number);
    assert_eq!((messages(&db, night), messages(&db, day)), (1, 1));
    // a pick writes live.ini again, with other lists, and the game still has the ones it loaded
    let ellen = library::list(&db.lock().unwrap(), "zzz").unwrap().into_iter().find(|m| m.name == "Ellen Joe Night").unwrap().id;
    library::set_enabled(&db.lock().unwrap(), "zzz", &[ellen], true).unwrap();
    flush_sends(&db);
    assert!(lists_there(&t).number != loaded.number);
    restarts(&db, started);
    assert_eq!(lists_known(), loaded, "the game said which it has");
    // back to Day: the game's list still has Ellen's day skin there, which the profile changed since
    assert_eq!((messages(&db, night), messages(&db, day)), (1, 2));

    // without the game's word the lists are unknown, and every character goes in by itself
    std::fs::remove_file(t.root.join("ZZMI").join("d3dx_user.ini")).unwrap();
    restarts(&db, started);
    assert_eq!(lists_known(), menu::Lists::default());
    assert!(messages(&db, night) > 5);
    // a number nobody knows is as good as none, and what the game saved before it started says nothing
    says(&t, loaded.number + 1);
    restarts(&db, started);
    assert_eq!(lists_known(), menu::Lists::default());
    says(&t, loaded.number);
    restarts(&db, std::time::SystemTime::now() + std::time::Duration::from_secs(1));
    assert_eq!(lists_known().number, lists_there(&t).number, "it starts with what the file has now");
}

#[test]
fn a_reload_nobody_saw_brings_its_lists() {
    let (t, db, _, night) = six("unseen-load");
    game_starts(&db);
    let first = lists_there(&t);
    says(&t, first.number);
    follow_game(&db.lock().unwrap(), "zzz");
    // many picks later the game's lists are still remembered
    let mods = library::list(&db.lock().unwrap(), "zzz").unwrap();
    for m in mods.iter().chain(&mods).chain(&mods) { library::set_enabled(&db.lock().unwrap(), "zzz", &[m.id.clone()], true).unwrap(); }
    let now = lists_there(&t);
    assert!(now.number != first.number && kept_lists(&db.lock().unwrap(), "zzz").len() <= KEEP_LISTS + 2);
    assert_eq!(kept_list(&db.lock().unwrap(), "zzz", first.number), Some(first.clone()));
    // the player pressed F10 in the game
    says(&t, now.number);
    follow_game(&db.lock().unwrap(), "zzz");
    assert_eq!(lists_known(), now);
    // one gachamod pressed: until the game saves, the number from before is old news
    crate::profiles::activate(&db.lock().unwrap(), night).unwrap();
    let newest = lists_there(&t);
    note_loaded(&db.lock().unwrap(), "zzz");
    says(&t, now.number);
    follow_game(&db.lock().unwrap(), "zzz");
    assert_eq!(lists_known(), newest);
    // the same content has the same number, and every other content another one
    let all = kept_lists(&db.lock().unwrap(), "zzz");
    for (i, a) in all.iter().enumerate() { for b in &all[..i] { assert!(a.number != b.number && a.group() != b.group() && a.of != b.of); } }
}

#[test]
fn gachamod_reloads_by_itself_unless_told_not_to() {
    let db = Db::memory().unwrap();
    assert!(crate::devtools::auto_reload_on(&db, "zzz"), "a setting nobody touched");
    for (raw, on) in [("0", false), ("1", true)] {
        db.set_setting("zzz.autoReload", raw).unwrap();
        assert_eq!(crate::devtools::auto_reload_on(&db, "zzz"), on);
    }
}

/// The owner's wish: no reload by itself for what nobody expects one for.
#[test]
fn only_changes_from_the_menu_reload_by_themselves() {
    use crate::devtools::{mark_behind, mark_changed, mark_toggled, menu_shows, reloads};
    // a name of its own: what is remembered about a game is every thread's
    let g = "asked-test";
    let asked = || reloads::with(g, |m| std::mem::take(&mut m.asked));
    mark_changed(g);
    mark_toggled(g);
    assert!(!asked(), "a fix or a mod in gachamod's window");
    menu_shows(g, true);
    mark_behind(g);
    assert!(!asked(), "a download that finished while the menu is open");
    mark_changed(g);
    assert!(asked(), "the same change made in the menu");
    mark_toggled(g);
    assert!(asked());
    menu_shows(g, false);
    mark_changed(g);
    assert!(!asked());
    reloads::ask(g);
    assert!(asked(), "Show in game");
    reload_requests();
}

/// A fix waits for the player's reload. A profile switch the game can show at once doesn't bring it in on the side.
#[test]
fn a_live_profile_switch_leaves_an_older_change_waiting() {
    let t = Tree::new("profile-older");
    for s in ["Maid", "DISABLED Bunny"] { t.add(&format!("Ellen Joe/{s}"), DRAWS); }
    let db = t.db();
    let by: HashMap<String, String> = library::scan(&db, "zzz").unwrap().into_iter().map(|m| (m.name, m.id)).collect();
    let d = db.lock().unwrap();
    let home = crate::profiles::list(&d, "zzz").unwrap()[0].id;
    let same = crate::profiles::create(&d, "zzz", "The same again", Some(home)).unwrap().id;
    let other = crate::profiles::create(&d, "zzz", "Night out", Some(home)).unwrap().id;
    crate::profiles::set_mods(&d, other, &[by["Bunny"].clone()], true).unwrap();
    drop(d);
    game_starts(&db);
    crate::devtools::mark_changed("zzz");
    let r = crate::profiles::activate(&db.lock().unwrap(), same).unwrap();
    assert!(!crate::devtools::reload_owed("zzz") && r.change.changed.is_empty(), "{:?}", r.change.notes);
    // one that needs the reload anyway takes it along
    crate::profiles::activate(&db.lock().unwrap(), other).unwrap();
    assert!(crate::devtools::reload_owed("zzz"));
    reload_requests();
}

#[test]
fn only_what_the_game_doesnt_have_needs_a_reload() {
    use crate::devtools::differs;
    let t = Tree::new("differs");
    t.add("Ellen Joe/Maid", DRAWS);
    t.add("Belle/Coat", &DRAWS.replace("0011aabb", "33dd44ee"));
    let db = t.db();
    let by: HashMap<String, String> = library::scan(&db, "zzz").unwrap().into_iter().map(|m| (m.name, m.id)).collect();
    // nobody switches in game here: on and off are folders, which need a reload
    game_starts(&db);
    let set = |n: &str, on: bool| { library::set_enabled(&db.lock().unwrap(), "zzz", &[by[n].clone()], on).unwrap(); };
    let both = vec!["Coat".to_string(), "Maid".to_string()];
    set("Maid", false);
    assert_eq!((reload_requests().len(), differs(&db, "zzz")), (1, (true, vec!["Maid".to_string()])));
    set("Coat", false);
    let (needed, mut names) = differs(&db, "zzz");
    names.sort();
    assert_eq!((needed, &names), (true, &both));
    // on again: the game has them
    set("Maid", true);
    set("Coat", true);
    assert_eq!(differs(&db, "zzz"), (false, vec![]));
    // a changed file needs one whatever is on
    crate::devtools::mark_changed("zzz");
    assert!(differs(&db, "zzz").0);
    // and what the reload took in is the game's from then on
    set("Maid", false);
    note_loaded(&db.lock().unwrap(), "zzz");
    crate::devtools::reloads::with("zzz", |m| m.content = false);
    assert!(!differs(&db, "zzz").0);
}

#[test]
fn a_profile_the_game_doesnt_know_goes_by_one_reload_when_that_is_shorter() {
    // 6 characters are 3.3 s of messages: longer than a reload of 2 s, not of 4 s, and never without automatic reloads
    for (took, auto, by_load) in [(2_000, "1", true), (0, "1", false), (4_000, "1", false), (2_000, "0", false)] {
        let (t, db, _, night) = six("unknown-profile");
        db.lock().unwrap().set_setting("zzz.autoReload", auto).unwrap();
        crate::devtools::reloads::with("zzz", |m| m.took = took);
        game_starts(&db);
        in_game_now(|l| l[0].config.lists = Default::default());
        crate::profiles::activate(&db.lock().unwrap(), night).unwrap();
        reload_requests();
        TEST_TAPS.with(|x| x.set(true));
        let sent = crate::progress::counted(|| flush_sends(&db)).1;
        let waiting = load(&db.lock().unwrap(), "zzz").waiting.len();
        if by_load {
            assert_eq!((sent, waiting, reload_requests().len()), (0, 6, 1));
            assert!(crate::devtools::reload_owed("zzz") && sends(|q| q.is_empty()));
            // live.ini asks for all of them at the load
            let ini = std::fs::read_to_string(t.mods.join(DIR).join("live.ini")).unwrap();
            assert!(ini.contains("if $asked != "), "{ini}");
        } else {
            assert_eq!((sent, waiting), (7, 0), "took {took}, auto {auto}: each by itself, and the mark");
        }
        // one it knows is one message, whatever a reload takes
        note_loaded(&db.lock().unwrap(), "zzz");
        let other = crate::profiles::list(&db.lock().unwrap(), "zzz").unwrap().into_iter().find(|p| p.id != night).unwrap().id;
        delivered(&db.lock().unwrap(), "zzz", &(1..=10).collect::<Vec<_>>());
        assert_eq!(messages(&db, other), 1);
    }
}

// ── a skin that came while the game runs ──

/// Install a mod for Ellen the way a download does, from its unpacked files to its place in her group.
fn installs(t: &Tree, db: &Shared, name: &str) -> String {
    let data = t.root.join("data");
    let staging = data.join("staging").join(name);
    std::fs::create_dir_all(&staging).unwrap();
    std::fs::write(staging.join("mod.ini"), DRAWS).unwrap();
    let meta = crate::install::InstallMeta { name: Some(name.into()), character: Some("Ellen Joe".into()), ..Default::default() };
    crate::install::place(db, &data, "zzz", &staging, &meta, &[]).unwrap().installed[0].id.clone()
}

/// The skins the menu says need a reload.
fn need_reload(db: &Shared) -> Vec<String> {
    info(&db.lock().unwrap(), "zzz").unwrap().groups.into_iter().flat_map(|g| g.mods).filter(|m| m.needs_reload).map(|m| m.name).collect()
}

/// What `flush` said, and whether keys were pressed for it.
fn pressed(flush: impl FnOnce() -> Vec<String>) -> (bool, Vec<String>) {
    let last = || sent(|l| l.iter().find(|(g, _)| g == "zzz").map(|(_, at)| *at));
    let before = last();
    let notes = flush();
    (last() != before, notes)
}

/// Pick a mod as the menu does: whether that needs a reload, whether keys were pressed for it, and the notes.
fn picks(db: &Shared, id: &str) -> (bool, bool, Vec<String>) {
    let (group, slot) = slot_of(&load(&db.lock().unwrap(), "zzz"), id).unwrap();
    let p = pick(&db.lock().unwrap(), "zzz", group, slot).unwrap();
    let (keys, notes) = pressed(|| flush_sends(db));
    (p.reload, keys, notes)
}

/// The reload key was pressed: the game reads its mods, takes what live.ini asks for and saves.
fn loads_again(t: &Tree, db: &Shared, game: &mut Played) {
    game.reload(db);
    note_loaded(&db.lock().unwrap(), "zzz");
    crate::devtools::reloads::with("zzz", |m| m.content = false);
    game.save(t);
    follow_game(&db.lock().unwrap(), "zzz");
}

#[test]
fn a_skin_installed_while_the_game_runs_comes_with_one_reload_and_no_keys() {
    // with automatic reloads and without them, where the player presses the key
    for auto in ["1", "0"] {
        let t = Tree::new("installed");
        for s in ["Maid", "Bunny"] { t.add(&format!("Ellen Joe/{s}"), DRAWS); }
        let db = t.db();
        db.lock().unwrap().set_setting("zzz.autoReload", auto).unwrap();
        let by = t.live(&db);
        library::set_enabled(&db.lock().unwrap(), "zzz", &[by["Maid"].clone()], true).unwrap();
        let (group, maid) = slot_of(&load(&db.lock().unwrap(), "zzz"), &by["Maid"]).unwrap();
        game_starts(&db);
        let mut game = Played { g: BTreeMap::from([(group, maid)]), ..Default::default() };
        game.save(&t);
        assert!(need_reload(&db).is_empty());

        let coat = installs(&t, &db, "Coat");
        assert_eq!(need_reload(&db), ["Coat"], "the menu says so before the click");
        assert_eq!(picks(&db, &coat), (true, false, vec![]), "a reload, and no keys: none shows a skin the game never read");
        assert!(showing(&db, &coat) && !held("zzz"));
        let g = info(&db.lock().unwrap(), "zzz").unwrap().groups.remove(0);
        assert!(g.waiting && g.active == slot_of(&load(&db.lock().unwrap(), "zzz"), &coat).unwrap().1);
        let ini = std::fs::read_to_string(t.mods.join(DIR).join("live.ini")).unwrap();
        assert!(ini.contains("if $asked != ") && ini.contains(&format!("  $g{group} = {}", g.active)), "the next load shows it: {ini}");
        assert!(crate::devtools::differs(&db, "zzz").0);
        let marks: Vec<Instant> = reload_requests().into_iter().map(|(_, at)| at).collect();
        assert_eq!(presses(&marks, Instant::now()), 1, "the install and the pick are one reload");

        // from the load on it switches by keys, both ways, and nothing asks for another reload
        loads_again(&t, &db, &mut game);
        let g = info(&db.lock().unwrap(), "zzz").unwrap().groups.remove(0);
        assert!(!g.waiting && g.active == game.g[&group] && need_reload(&db).is_empty());
        for id in [&by["Bunny"], &coat] {
            assert_eq!(picks(&db, id), (false, true, vec![]));
            assert!(showing(&db, id));
        }
        assert!(reload_requests().is_empty() && !crate::devtools::differs(&db, "zzz").0);
    }
}

#[test]
fn a_skin_whose_files_changed_waits_for_the_reload_that_brings_them() {
    let t = Tree::new("stale");
    for s in ["Maid", "Bunny"] { t.add(&format!("Ellen Joe/{s}"), DRAWS); }
    let db = t.db();
    let by = t.live(&db);
    library::set_enabled(&db.lock().unwrap(), "zzz", &[by["Maid"].clone()], true).unwrap();
    let (group, maid) = slot_of(&load(&db.lock().unwrap(), "zzz"), &by["Maid"]).unwrap();
    game_starts(&db);
    let mut game = Played { g: BTreeMap::from([(group, maid)]), ..Default::default() };
    game.save(&t);
    // new files over the old ones, without gachamod's lines
    t.add("Ellen Joe/Bunny", &format!("{DRAWS}ps-t0 = ResourceNew\n"));
    library::scan(&db, "zzz").unwrap();
    assert_eq!(need_reload(&db), ["Bunny"]);
    assert_eq!(picks(&db, &by["Bunny"]), (true, false, vec![]));
    // the other one is as the game read it
    assert_eq!(picks(&db, &by["Maid"]), (false, true, vec![]));
    assert!(!info(&db.lock().unwrap(), "zzz").unwrap().groups[0].waiting, "the newer pick is the one that counts");
    loads_again(&t, &db, &mut game);
    assert_eq!(picks(&db, &by["Bunny"]), (false, true, vec![]));
}

#[test]
fn a_new_skin_picked_in_gachamods_window_waits_without_keys_held_for_later() {
    let t = Tree::new("own-window");
    t.add("Ellen Joe/Maid", DRAWS);
    let db = t.db();
    t.live(&db);
    game_starts(&db);
    let coat = installs(&t, &db, "Coat");
    let ch = library::set_enabled(&db.lock().unwrap(), "zzz", std::slice::from_ref(&coat), true).unwrap();
    assert_eq!(ch.notes, ["It shows after the game reloads"]);
    assert_eq!(pressed(|| hold_sends(&db)), (false, vec![]));
    assert!(!held("zzz") && load(&db.lock().unwrap(), "zzz").waiting.len() == 1);
    let marks: Vec<Instant> = reload_requests().into_iter().map(|(_, at)| at).collect();
    assert_eq!(presses(&marks, Instant::now()), 1);
}

#[test]
fn a_skin_installed_with_the_game_closed_needs_nothing() {
    let t = Tree::new("closed");
    t.add("Ellen Joe/Maid", DRAWS);
    let db = t.db();
    t.live(&db);
    let coat = installs(&t, &db, "Coat");
    assert!(need_reload(&db).is_empty());
    let (group, slot) = slot_of(&load(&db.lock().unwrap(), "zzz"), &coat).unwrap();
    let p = pick(&db.lock().unwrap(), "zzz", group, slot).unwrap();
    assert!(!p.reload && !p.send && !held("zzz"));
    assert_eq!(saved_values(&t.root.join("ZZMI")).get(&format!("g{group}")), Some(&(slot as f64)), "its next start shows it");
}

#[test]
fn what_is_picked_while_the_game_reads_its_mods_goes_in_after_that() {
    let t = Tree::new("reading");
    for s in ["Maid", "Bunny"] { t.add(&format!("Ellen Joe/{s}"), DRAWS); }
    let db = t.db();
    let by = t.live(&db);
    game_starts(&db);
    let other = if showing(&db, &by["Maid"]) { "Bunny" } else { "Maid" };
    crate::devtools::reloads::with("zzz", |m| m.loading = true);
    assert_eq!(picks(&db, &by[other]), (false, false, vec![]));
    assert!(held("zzz"));
    crate::devtools::reloads::with("zzz", |m| m.loading = false);
    assert_eq!(pressed(|| flush_sends(&db)), (true, vec![]));
    assert!(!held("zzz") && reload_requests().is_empty());
}

// ── quick picks ──

/// A game that hears the keys gachamod presses, a frame at a time, the way live.ini tells the real one to.
#[derive(Default)]
struct Hears {
    now: u64, frame: u64, held: HashSet<u16>, last: HashSet<u16>, group: u32,
    shows: BTreeMap<u32, u32>, took: usize, begun: usize, asked: usize,
    /// What happens while keys go in, by its time (ms): the player's next clicks.
    later: Vec<(u64, Box<dyn FnOnce()>)>,
}
type Hearing = std::rc::Rc<std::cell::RefCell<Hears>>;
thread_local! { static HEARS: std::cell::RefCell<Option<Hearing>> = const { std::cell::RefCell::new(None) }; }

fn hears(frame: u64) -> Hearing {
    let game: Hearing = std::rc::Rc::new(std::cell::RefCell::new(Hears { frame, ..Default::default() }));
    HEARS.with(|h| *h.borrow_mut() = Some(game.clone()));
    game
}

/// `deliver` in a test that has such a game.
pub(super) fn stand_in(steps: &[hands::Step], stop: &dyn Fn() -> bool) -> Option<hands::Went> {
    let game = HEARS.with(|h| h.borrow().clone())?;
    game.borrow_mut().begun += 1;
    Some(hands::press_unless(&Keyboard(game), steps, &unheard(steps, stop)))
}

struct Keyboard(Hearing);
impl hands::Desk for Keyboard {
    fn front(&self) -> hands::Front { hands::Front::Menu }
    fn title(&self, _title: &str) {}
    fn keys(&self, codes: &[u16], up: bool) { let mut g = self.0.borrow_mut(); for c in codes { if up { g.held.remove(c); } else { g.held.insert(*c); } } }
    fn wait(&self, ms: u64) { for _ in 0..ms { passes(&self.0); } }
}

/// One millisecond.
fn passes(game: &Hearing) {
    let due = {
        let mut g = game.borrow_mut();
        g.now += 1;
        let now = g.now;
        let (due, later): (Vec<_>, Vec<_>) = std::mem::take(&mut g.later).into_iter().partition(|(at, _)| *at <= now);
        g.later = later;
        due
    };
    for (_, click) in due { click(); }
    let mut g = game.borrow_mut();
    if !g.now.is_multiple_of(g.frame) { return; }
    const CLEAR: u16 = 0x0C;
    let new: Vec<u16> = g.held.difference(&g.last).copied().collect();
    g.last = g.held.clone();
    if new.contains(&CLEAR) { g.group = 0; }
    if !g.held.contains(&CLEAR) { return; }
    let number: u32 = (0..BITS as u16).filter(|i| g.held.contains(&(0x7C + i))).map(|i| 1 << i).sum();
    if new.contains(&0x86) { g.group = number; }
    if new.contains(&0x87) {
        let group = g.group;
        if group == 0 { g.asked += 1; } else { g.shows.insert(group, number); g.took += 1; }
        g.group = 0;
    }
}

/// Ten clicks on ten skins of one character, `every` ms apart, each with its own call. How many messages the game took, how
/// many were begun, and whether everything ends on the last one.
fn ten_clicks(every: u64, frame: u64) -> (usize, usize) {
    let t = Tree::new("quick");
    for i in 0..10 { t.add(&format!("Ellen Joe/Skin {i}"), DRAWS); }
    let db = t.db();
    let by = t.live(&db);
    game_starts(&db);
    let store = load(&db.lock().unwrap(), "zzz");
    let places: Vec<(u32, u32)> = [3, 8, 1, 6, 0, 9, 4, 7, 2, 5].iter().map(|i| slot_of(&store, &by[&format!("Skin {i}")]).unwrap()).collect();
    let (group, last) = places[9];
    let game = hears(frame);
    for (i, (g, s)) in places.iter().copied().enumerate() {
        let db = db.clone();
        game.borrow_mut().later.push((1 + i as u64 * every, Box::new(move || { pick(&db.lock().unwrap(), "zzz", g, s).unwrap(); })));
    }
    while !game.borrow().later.is_empty() || held("zzz") { if held("zzz") { assert!(flush_sends(&db).is_empty()); } else { passes(&game); } }
    assert_eq!(game.borrow().shows.get(&group), Some(&last), "the game shows the last one");
    let g = info(&db.lock().unwrap(), "zzz").unwrap().groups.remove(0);
    assert_eq!((g.active, g.waiting, g.coming), (last, false, false));
    assert!(reload_requests().is_empty(), "no reload for skins the game has");
    // and what the game saves then is no pick it missed
    std::thread::sleep(std::time::Duration::from_millis(5));
    std::fs::write(t.root.join("ZZMI").join("d3dx_user.ini"), format!("[Constants]\n$\\gachamod\\live\\g{group} = {last}\n")).unwrap();
    load_synced(&db.lock().unwrap(), "zzz");
    assert!(!held("zzz") && resent(|l| l.is_empty()));
    let out = (game.borrow().took, game.borrow().begun);
    HEARS.with(|h| *h.borrow_mut() = None);
    out
}

#[test]
fn ten_quick_picks_end_on_the_last_with_one_message() {
    for frame in [7, 16, 50] {
        let (took, begun) = ten_clicks(100, frame);
        assert!(took <= 2, "frames of {frame} ms: {took} messages");
        assert!(begun <= 10);
    }
    // a second between them: every one shows
    assert_eq!(ten_clicks(1000, 16), (10, 10));
}

#[test]
fn a_message_cut_short_leaves_nothing_behind_for_the_next() {
    for frame in [4, 16, 33, 50] {
        for at in 0..number_steps(5, 6).len() {
            let game = hears(frame);
            let count = std::cell::Cell::new(0);
            let steps = number_steps(5, 6);
            let went = stand_in(&steps, &|| { count.set(count.get() + 1); count.get() > at });
            let whole = at + 3 > steps.len();
            assert_eq!((went, game.borrow().shows.contains_key(&5)), (Some(if whole { hands::Went::All } else { hands::Went::Cut }), whole), "cut at {at}, frames of {frame} ms");
            assert!(game.borrow().held.is_empty() && game.borrow().last.is_empty(), "the loader saw every key up");
            // a question with no group, then another character's pick
            stand_in(&number_steps(0, menu::TELL), &|| false);
            stand_in(&number_steps(9, 3), &|| false);
            assert_eq!((game.borrow().asked, game.borrow().shows.get(&9)), (1, Some(&3)));
            assert_eq!(game.borrow().shows.get(&5), whole.then_some(&6));
        }
    }
    HEARS.with(|h| *h.borrow_mut() = None);
}

#[test]
fn a_newer_pick_ends_the_wait_for_the_older_one() {
    let first = wait_for("zzz", &[(1, 2), (4, 1)]);
    assert!(!overtaken("zzz", 1, first));
    let second = wait_for("zzz", &[(1, 3)]);
    assert!(overtaken("zzz", 1, first) && !overtaken("zzz", 1, second));
    assert!(!overtaken("zzz", 4, first), "another character's isn't");
    // the older wait is over: what the game saves for the group still isn't the player's
    arriving(|l| l.retain(|a| a.2 != first));
    assert!(arriving(|l| l.iter().any(|a| a.1 == 1)));
    // and one that isn't pressed yet ends it too
    queue_send("zzz", 1, 2);
    assert!(overtaken("zzz", 1, second));
    arriving(|l| l.clear());
    sends(|q| q.clear());
}

#[test]
fn a_pick_that_gets_here_after_a_newer_click_is_nothing() {
    clicked("zzz", 1, 10);
    clicked("zzz", 1, 12);
    clicked("zzz", 1, 11);
    clicked("zzz", 2, 15);
    assert!(!is_newest("zzz", 1, 11) && is_newest("zzz", 1, 12) && is_newest("zzz", 2, 15) && is_newest("gi", 1, 1));
    assert!(!is_last(12) && is_last(15));
    clicks(|l| l.clear());
}

#[test]
fn quick_picks_of_skins_the_game_hasnt_read_are_one_reload_and_the_last_shows() {
    let t = Tree::new("quick-new");
    t.add("Ellen Joe/Maid", DRAWS);
    let db = t.db();
    let by = t.live(&db);
    let (group, maid) = slot_of(&load(&db.lock().unwrap(), "zzz"), &by["Maid"]).unwrap();
    game_starts(&db);
    let game = hears(16);
    let new: Vec<String> = ["Coat", "Shark", "Bikini"].iter().map(|n| installs(&t, &db, n)).collect();
    // the first click reloads the game
    assert_eq!(picks(&db, &new[0]), (true, false, vec![]));
    let marks: Vec<Instant> = reload_requests().into_iter().map(|(_, at)| at).collect();
    assert_eq!(presses(&marks, Instant::now()), 1);
    let mut played = Played { g: BTreeMap::from([(group, maid)]), ..Default::default() };
    played.reload(&db);
    crate::devtools::reloads::pressed("zzz", Some(1), vec![]);
    note_loaded(&db.lock().unwrap(), "zzz");
    crate::devtools::reloads::with("zzz", |m| m.content = false);
    // the others come while it reads its mods
    for i in 0..9 { assert_eq!(picks(&db, &new[(i + 1) % 3]), (false, false, vec![])); }
    let g = info(&db.lock().unwrap(), "zzz").unwrap().groups.remove(0);
    assert!(g.coming && !g.waiting && showing(&db, &new[0]));
    picks(&db, &new[2]);
    crate::devtools::reloads::with("zzz", |m| m.loading = false);
    send_held(&db, "zzz");
    let bikini = slot_of(&load(&db.lock().unwrap(), "zzz"), &new[2]).unwrap().1;
    assert_eq!((game.borrow().shows.get(&group), game.borrow().took), (Some(&bikini), 1));
    let g = info(&db.lock().unwrap(), "zzz").unwrap().groups.remove(0);
    assert!(!g.coming && !g.waiting && g.active == bikini && reload_requests().is_empty() && !crate::devtools::differs(&db, "zzz").0);
    HEARS.with(|h| *h.borrow_mut() = None);
}

/// A published body: the first line of a chain is missing, and the draw stands behind it.
const SLIP: &str = "[TextureOverrideBody]\nhash = 0011aabb\nib = ResourceIB\nps-t0 = ResourceA\nelse if $top == 1\nps-t0 = ResourceB\nendif\ndrawindexed = auto\n";

#[test]
fn a_gate_an_older_version_got_wrong_is_written_again_at_the_next_scan() {
    let t = Tree::new("slip");
    t.add("Ellen Joe/Maid", SLIP);
    t.add("Ellen Joe/Bunny", DRAWS);
    let db = t.db();
    let maid = t.live(&db)["Maid"].clone();
    let ini = || Path::new(&row(&db, &maid).path).join("mod.ini");
    let text = || std::fs::read_to_string(ini()).unwrap();
    let right = text();
    assert!(right.contains(LIST), "{right}");
    // the chain was the gate's own else, so the draw only ran with the skin not picked
    let (g, s) = slot_of(&load(&db.lock().unwrap(), "zzz"), &maid).unwrap();
    let wrong = format!("[TextureOverrideBody]\nhash = 0011aabb\n; gachamod:added\nmatch_priority = 0\n; gachamod:begin\nrun = CommandList\\gachamod\\live\\Seen{g}\nif {}\n\
ib = ResourceIB\nps-t0 = ResourceA\nelse if $top == 1\nps-t0 = ResourceB\n; gachamod:was endif\n; this endif closes no if, so the loader skips it\ndrawindexed = auto\nendif\n; gachamod:end\n", gate(g, s));
    std::fs::write(ini(), &wrong).unwrap();
    game_starts(&db);
    assert!(shows_in_game("zzz", &maid));
    library::scan(&db, "zzz").unwrap();
    assert_eq!(text(), right);
    // with a copy of what was there, as with every write
    {
        let d = db.lock().unwrap();
        let b = backups::list(&d, Some("zzz"), None).unwrap().into_iter().find(|b| b.mod_id == maid).unwrap();
        assert_eq!((b.label.as_str(), std::fs::read_to_string(backups::folder(&d, &b.id).join("mod.ini")).unwrap()), ("Before switching Maid in game again", wrong));
    }
    assert!(!shows_in_game("zzz", &maid), "the running game has the old lines until it loads the mods again");
    note_loaded(&db.lock().unwrap(), "zzz");
    library::scan(&db, "zzz").unwrap();
    assert!(shows_in_game("zzz", &maid) && text() == right, "once");
    set_all(&db.lock().unwrap(), "zzz", false).unwrap();
    assert_eq!(text(), SLIP);
}

#[test]
fn a_variable_counts_as_declared_only_where_the_loader_finds_it() {
    let t = Tree::new("declared");
    let body = "if $hat == 1\nib = ResourceA\nelse\nib = ResourceB\nendif\ndrawindexed = auto\n";
    for (name, space) in [("Maid", ""), ("Bunny", "namespace = Mine\n")] {
        t.add(&format!("Ellen Joe/{name}"), &format!("{space}[TextureOverrideBody]\nhash = 0011aabb\n{body}"));
        std::fs::write(t.mods.join("Ellen Joe").join(name).join("toggles.ini"), format!("{space}[Constants]\nglobal persist $hat = 0\n")).unwrap();
    }
    let db = t.db();
    t.live(&db);
    let lists = |name: &str| std::fs::read_to_string(t.mods.join("Ellen Joe").join(name).join("mod.ini")).unwrap().contains(LIST);
    assert!(lists("Maid"), "a file without a namespace asks its own variables only, so the loader drops the if");
    assert!(!lists("Bunny"));
}
