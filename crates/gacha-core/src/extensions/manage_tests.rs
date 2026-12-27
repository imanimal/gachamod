//! What an extension may change, every way round it that came to mind, and packages made from an answer.
use super::made::{look, make, source, Answer};
use super::manage::{self, Pace, MAX_MODS};
use super::*;
use crate::games::{self, GamePaths};
use crate::library;
use crate::queue::QueueRequest;
use std::time::{Duration, Instant};

const ALL: [&str; 5] = ABILITIES;

fn pkg(id: &str, abilities: &[&str]) -> serde_json::Value {
    serde_json::json!({
        "format": 1, "id": id, "name": "Build notes", "version": "1.0.0", "author": "Player",
        "page": { "title": "Notes", "entry": "notes.html" },
        "permissions": { "library": true, "manage": abilities }
    })
}

fn write(dir: &Path, m: &serde_json::Value) {
    fs::create_dir_all(dir).unwrap();
    fs::write(dir.join(MANIFEST), serde_json::to_vec(m).unwrap()).unwrap();
    fs::write(dir.join("notes.html"), "<!doctype html><script src=\"notes.js\"></script>").unwrap();
    fs::write(dir.join("notes.js"), "1").unwrap();
}

fn hat(v: &str) -> BTreeMap<String, String> { BTreeMap::from([("mod.ini:hat".to_string(), v.to_string())]) }

fn all_keys(m: &serde_json::Value) -> Vec<String> { keys(&serde_json::from_value::<Manifest>(m.clone()).unwrap().permissions, &[]) }

/// A game with mods on disk, an app data folder beside it, and the ids by name.
struct Bed { tmp: tempfile::TempDir, db: crate::db::Shared }
impl Bed {
    fn new() -> Bed {
        let tmp = tempfile::tempdir().unwrap();
        let mods = tmp.path().join("ZZMI").join("Mods");
        for (name, ini) in [("Alpha", "[Constants]\nglobal persist $hat = 0\nglobal persist $size = 1\nglobal $secret = 0\n[KeyHat]\nkey = h\ntype = cycle\n$hat = 0,1\n[TextureOverrideBody]\nhash = 0011aabb\n"),
            ("Beta", "[TextureOverrideBody]\nhash = 0011aacc\n"), ("Gamma", "[TextureOverrideBody]\nhash = 0011aadd\n")] {
            fs::create_dir_all(mods.join(name)).unwrap();
            fs::write(mods.join(name).join("mod.ini"), ini).unwrap();
        }
        let db = Db::memory().unwrap();
        games::save_paths(&db, "zzz", &GamePaths {
            importer_dir: Some(tmp.path().join("ZZMI").to_string_lossy().into_owned()), mods_dir: Some(mods.to_string_lossy().into_owned()), ..Default::default()
        }).unwrap();
        let db = std::sync::Arc::new(std::sync::Mutex::new(db));
        library::scan(&db, "zzz").unwrap();
        Bed { tmp, db }
    }
    fn data(&self) -> PathBuf { self.tmp.path().join("data") }
    fn id_of(&self, name: &str) -> String { library::list(&self.db.lock().unwrap(), "zzz").unwrap().into_iter().find(|m| m.name == name).unwrap().id }
    fn on(&self, name: &str) -> bool { library::list(&self.db.lock().unwrap(), "zzz").unwrap().into_iter().find(|m| m.name == name).unwrap().enabled }
    /// Install a package with these abilities, said yes to or not.
    fn install(&self, id: &str, abilities: &[&str], yes: bool) -> Installed {
        let src = self.tmp.path().join("src").join(id);
        let m = pkg(id, abilities);
        write(&src, &m);
        let yes = if yes { all_keys(&m) } else { Vec::new() };
        install_folder(&self.db.lock().unwrap(), &self.data(), &src, &yes).unwrap().extension
    }
}

fn says<T: std::fmt::Debug>(r: Result<T>, words: &str) { let e = r.unwrap_err().to_string(); assert!(e.contains(words), "{e:?} should say {words:?}"); }

#[test]
fn a_manifest_lists_only_known_abilities() {
    let ok = |v: serde_json::Value| check(serde_json::from_value(v).unwrap(), None);
    assert_eq!(ok(pkg("a-b", &["mods", "mods", "menu"])).unwrap().permissions.manage, ["mods", "menu"]);
    for no in ["delete", "settings", "ai", "extensions", "Mods", "", "*", "mods "] {
        says(ok(pkg("a-b", &["mods", no])), "isn't something permissions.manage can list");
    }
    // a list with a package that names one doesn't show it
    let ix = |a: &str| parse_index(&format!(r#"{{ "format": 1, "packages": [{{ "id": "a-b", "name": "A", "version": "1.0.0", "download": "https://x/a.zip",
        "sha256": "{}", "size": 1, "permissions": {{ "manage": ["{a}"] }} }}] }}"#, "a".repeat(64))).unwrap().packages.len();
    assert_eq!((ix("mods"), ix("delete")), (1, 0));
}

#[test]
fn checks_menu_entries() {
    let with = |menus: serde_json::Value, page: bool, abilities: &[&str]| {
        let mut v = pkg("a-b", abilities);
        if !page { v.as_object_mut().unwrap().remove("page"); }
        v["menus"] = menus;
        check(serde_json::from_value(v).unwrap(), None)
    };
    let one = |x: serde_json::Value| serde_json::json!([x]);
    let m = with(one(serde_json::json!({ "id": "wear", "title": " Wear it ", "on": "mod", "entry": "p.html" })), false, &["menu"]).unwrap();
    assert_eq!((m.kind(), m.menus[0].title.as_str()), ("extension", "Wear it"));
    assert!(with(one(serde_json::json!({ "id": "wear", "title": "Wear", "on": "character" })), true, &["menu"]).is_ok(), "it opens the page");
    says(with(one(serde_json::json!({ "id": "wear", "title": "Wear", "on": "character" })), false, &["menu"]), "opens nothing");
    says(with(one(serde_json::json!({ "id": "wear", "title": "Wear", "on": "mod" })), true, &["mods"]), "Add \"menu\"");
    says(with(one(serde_json::json!({ "id": "wear", "title": "Wear", "on": "game" })), true, &["menu"]), "needs \"on\"");
    says(with(one(serde_json::json!({ "id": "wear", "title": "", "on": "mod" })), true, &["menu"]), "title");
    says(with(one(serde_json::json!({ "id": "a b", "title": "Wear", "on": "mod" })), true, &["menu"]), "needs a separate id");
    says(with(one(serde_json::json!({ "id": "x", "title": "Wear", "on": "mod", "entry": "../x.html" })), true, &["menu"]), "isn't a path inside");
    let two = serde_json::json!([{ "id": "x", "title": "A", "on": "mod" }, { "id": "x", "title": "B", "on": "mod" }]);
    says(with(two, true, &["menu"]), "needs a separate id");
}

#[test]
fn nothing_changes_without_the_ability() {
    let b = Bed::new();
    let a = b.id_of("Alpha");
    assert!(b.on("Alpha"));
    b.install("reads-only", &[], true);
    b.install("menu-only", &["menu"], true);
    let (db, data) = (b.db.lock().unwrap(), b.data());
    for id in ["reads-only", "menu-only"] {
        says(manage::set_mods(&db, &data, id, "zzz", std::slice::from_ref(&a), false, false), "doesn't ask for \"mods\" in permissions.manage");
        says(manage::options(&db, &data, id, "zzz", &a), "doesn't ask for \"options\" in permissions.manage");
        says(manage::set_options(&db, &data, id, "zzz", &a, &hat("1"), false), "doesn't ask for \"options\" in permissions.manage");
        says(manage::profiles(&db, &data, id, "zzz"), "doesn't ask for \"profiles\" in permissions.manage");
        says(manage::use_profile(&db, &data, id, "zzz", 1, false), "doesn't ask for \"profiles\" in permissions.manage");
        says(manage::save_profile(&db, &data, id, "zzz", "Mine", false), "doesn't ask for \"profiles\" in permissions.manage");
        says(manage::download(&db, &data, id, "zzz", QueueRequest::default()), "doesn't ask for \"install\" in permissions.manage");
    }
    says(manage::set_mods(&db, &data, "not-there", "zzz", &[a], false, false), "isn't installed");
    drop(db);
    assert!(b.on("Alpha"));
}

#[test]
fn turns_only_this_games_mods_on_and_off() {
    let b = Bed::new();
    b.install("wears", &ALL, true);
    let (a, c) = (b.id_of("Alpha"), b.id_of("Gamma"));
    let (db, data) = (b.db.lock().unwrap(), b.data());
    let set = |id: &str, game: &str, ids: &[String], on: bool| manage::set_mods(&db, &data, id, game, ids, on, false);
    let change = set("wears", "zzz", &[a.clone(), a.clone(), c.clone()], false).unwrap();
    assert_eq!(change.changed.len(), 2, "the same id twice is one mod");
    // the whole step goes back with what the app's own Undo uses
    let states = change.states;
    assert_eq!(states.was.mods.len(), 2);

    says(set("wears", "zzz", &[a.clone(), "made-up".into()], true), "There's no mod \"made-up\"");
    says(set("wears", "gi", std::slice::from_ref(&a), true), "");
    drop(db);
    assert!(!b.on("Alpha"), "nothing of a refused call happened");

    b.install("wears-more", &ALL, true);
    let (db, data) = (b.db.lock().unwrap(), b.data());
    let many: Vec<String> = (0..=MAX_MODS).map(|i| format!("m{i}")).collect();
    says(manage::set_mods(&db, &data, "wears-more", "zzz", &many, true, false), "50 mods at a time");
    says(manage::set_mods(&db, &data, "wears-more", "zzz", &[], true, false), "at least one");
    says(manage::set_mods(&db, &data, "wears-more", "zzz", &[a], true, true), "moving mod files");
}

#[test]
fn stays_with_the_games_it_is_for() {
    let b = Bed::new();
    let src = b.tmp.path().join("src").join("for-gi");
    let mut m = pkg("for-gi", &ALL);
    m["games"] = serde_json::json!(["gi"]);
    write(&src, &m);
    install_folder(&b.db.lock().unwrap(), &b.data(), &src, &all_keys(&m)).unwrap();
    let a = b.id_of("Alpha");
    let (db, data) = (b.db.lock().unwrap(), b.data());
    says(manage::set_mods(&db, &data, "for-gi", "zzz", std::slice::from_ref(&a), false, false), "isn't for this game");
    says(manage::options(&db, &data, "for-gi", "zzz", &a), "isn't for this game");
    says(manage::download(&db, &data, "for-gi", "zzz", QueueRequest::default()), "isn't for this game");
}

#[test]
fn a_permission_taken_away_stops_its_calls() {
    let b = Bed::new();
    b.install("wears", &["mods", "profiles"], true);
    let a = b.id_of("Alpha");
    let (db, data) = (b.db.lock().unwrap(), b.data());
    allow(&db, &data, "wears", "manage:mods", false).unwrap();
    says(manage::set_mods(&db, &data, "wears", "zzz", std::slice::from_ref(&a), false, false), "You took away the permission Build notes needs for this");
    assert!(manage::profiles(&db, &data, "wears", "zzz").is_ok(), "the others stay");
    assert!(!active(&db, &data, "wears").unwrap().0.permissions.manage.contains(&"mods".to_string()));
    assert_eq!(get(&db, &data, "wears").unwrap().taken, ["manage:mods"]);
    allow(&db, &data, "wears", "library", false).unwrap();
    assert!(!active(&db, &data, "wears").unwrap().0.permissions.library);
    allow(&db, &data, "wears", "manage:mods", true).unwrap();
    assert!(manage::set_mods(&db, &data, "wears", "zzz", &[a], false, false).is_ok(), "given back, nothing to agree to again");
    says(allow(&db, &data, "wears", "manage:install", true), "doesn't ask for that");
    // an update keeps it taken away
    drop(db);
    let e = b.install("wears", &["mods", "profiles"], false);
    assert!(e.enabled && e.taken == ["library"]);
}

#[test]
fn a_web_address_taken_away_is_said() {
    let mut v = pkg("a-b", &[]);
    v["permissions"]["net"] = serde_json::json!(["https://api.example.com"]);
    let mut m = check(serde_json::from_value(v).unwrap(), None).unwrap();
    m.taken = vec!["net:https://api.example.com".into()];
    m.permissions = without(&m.permissions, &m.taken);
    says(allowed_url(&m, "https://api.example.com/x"), "You took away the permission Build notes needs for this");
    says(allowed_url(&m, "https://other.example.com/x"), "doesn't ask for");
}

#[test]
fn an_update_that_asks_for_more_waits_for_a_yes() {
    let b = Bed::new();
    assert!(b.install("wears", &["mods"], true).enabled);
    let e = b.install("wears", &["mods", "options"], false);
    assert!(!e.enabled);
    assert_eq!(e.pending, ["manage:options"]);
    let a = b.id_of("Alpha");
    let (db, data) = (b.db.lock().unwrap(), b.data());
    // not even what it had before works while it waits
    says(manage::set_mods(&db, &data, "wears", "zzz", std::slice::from_ref(&a), false, false), "asks for more than you said yes to");
    says(page_file(&db, &data, "wears", "notes.html"), "asks for more than you said yes to");
    says(set_enabled(&db, &data, "wears", true, &[]), "asks for more than you said yes to");
    says(set_enabled(&db, &data, "wears", true, &["manage:install".into()]), "asks for more than you said yes to");
    assert!(!get(&db, &data, "wears").unwrap().enabled);
    set_enabled(&db, &data, "wears", true, &["manage:options".into()]).unwrap();
    assert!(get(&db, &data, "wears").unwrap().enabled);
    assert!(manage::options(&db, &data, "wears", "zzz", &a).is_ok());
}

#[test]
fn a_package_from_before_gets_no_ability_by_itself() {
    // an older gachamod installed it and never showed `manage`, which it didn't know
    let b = Bed::new();
    write(&root(&b.data()).join("older"), &pkg("older", &["mods"]));
    let db = b.db.lock().unwrap();
    db.set_setting(STATE_SETTING, r#"{"older":{"on":true,"at":1}}"#).unwrap();
    let e = get(&db, &b.data(), "older").unwrap();
    assert_eq!((e.enabled, e.pending), (false, vec!["manage:mods".to_string()]));
    // without it, it goes on as it was
    write(&root(&b.data()).join("older"), &pkg("older", &[]));
    assert!(get(&db, &b.data(), "older").unwrap().enabled);
}

#[test]
fn a_linked_folder_that_asks_for_more_later_goes_off() {
    let b = Bed::new();
    let src = b.tmp.path().join("dev");
    write(&src, &pkg("dev-pkg", &["mods"]));
    let db = b.db.lock().unwrap();
    assert!(link_folder(&db, &b.data(), &src, &all_keys(&pkg("dev-pkg", &["mods"]))).unwrap().enabled);
    write(&src, &pkg("dev-pkg", &["mods", "install"]));
    says(active(&db, &b.data(), "dev-pkg"), "asks for more than you said yes to");
    write(&src, &pkg("dev-pkg", &["mods"]));
    assert!(active(&db, &b.data(), "dev-pkg").is_ok());
}

#[test]
fn another_package_under_an_old_id_starts_from_nothing() {
    let b = Bed::new();
    b.install("wears", &["mods"], true);
    remove(&b.db.lock().unwrap(), &b.data(), "wears").unwrap();
    assert!(!b.install("wears", &["mods"], false).enabled, "the yes was for the one that was removed");
}

#[test]
fn sets_only_options_the_mod_saves() {
    let b = Bed::new();
    b.install("toggles", &["options"], true);
    b.install("toggles-too", &["options"], true);
    let a = b.id_of("Alpha");
    let (db, data) = (b.db.lock().unwrap(), b.data());
    let list = manage::options(&db, &data, "toggles", "zzz", &a).unwrap();
    assert_eq!(list.iter().map(|o| o.id.as_str()).collect::<Vec<_>>(), ["mod.ini:hat", "mod.ini:size"]);
    let set = |id: &str, o: &str, v: &str| manage::set_options(&db, &data, id, "zzz", &a, &BTreeMap::from([(o.to_string(), v.to_string())]), false).map(|mut l| l.remove(0));
    let r = set("toggles", "mod.ini:hat", "1").unwrap();
    assert_eq!((r.was.value.as_str(), r.now.value.as_str()), ("0", "1"));
    let now = |i: usize| manage::options(&db, &data, "toggles", "zzz", &a).unwrap()[i].value.clone();
    assert_eq!(now(0).as_deref(), Some("1"));
    says(set("toggles", "mod.ini:hat", "7"), "isn't one of 0, 1");
    says(set("toggles", "mod.ini:secret", "1"), "has no option");
    says(set("toggles", "../other.ini:hat", "1"), "has no option");
    // several at once: one that doesn't fit leaves the others as they were
    let two = BTreeMap::from([("mod.ini:hat".to_string(), "0".to_string()), ("mod.ini:size".to_string(), "1\nrun = x".to_string())]);
    says(manage::set_options(&db, &data, "toggles", "zzz", &a, &two, false), "isn't one of 1");
    assert_eq!(now(0).as_deref(), Some("1"));
    assert!(set("toggles-too", "mod.ini:size", "1").is_ok());
    says(manage::options(&db, &data, "toggles", "zzz", "nope"), "There's no mod");
    // the game rewrites them when it closes: the app's own rule
    crate::launch::TEST_RUNNING.with(|r| r.set(true));
    let r = set("toggles-too", "mod.ini:hat", "0");
    crate::launch::TEST_RUNNING.with(|r| r.set(false));
    says(r, "Close the game first");
}

#[test]
fn switches_and_makes_only_this_games_profiles() {
    let b = Bed::new();
    b.install("sets", &["profiles"], true);
    let (db, data) = (b.db.lock().unwrap(), b.data());
    let r = manage::save_profile(&db, &data, "sets", "zzz", "  Raid  ", false).unwrap();
    assert_eq!((r.profile.name.as_str(), r.profile.active), ("Raid", true));
    let first = manage::profiles(&db, &data, "sets", "zzz").unwrap().into_iter().find(|p| !p.active).unwrap();
    assert!(manage::use_profile(&db, &data, "sets", "zzz", first.id, false).unwrap().profile.active);
    let other = crate::profiles::list(&db, "gi").unwrap()[0].id;
    says(manage::use_profile(&db, &data, "sets", "zzz", other, false), "no such profile for this game");
    says(manage::save_profile(&db, &data, "sets", "zzz", " ", false), "needs a name");
}

#[test]
fn downloads_only_a_file_of_a_gamebanana_page() {
    let b = Bed::new();
    b.install("gets", &["install"], true);
    let (db, data) = (b.db.lock().unwrap(), b.data());
    let ok = QueueRequest { game: "zzz".into(), gb_mod_id: 12, file_id: 34, url: "https://evil.example/x.exe".into(), ..Default::default() };
    let mut with = ok.clone();
    with.alternates = vec![crate::queue::AltFile { file_id: 1, url: "https://evil.example/y".into(), ..Default::default() }];
    with.meta.replaces = Some("someone".into());
    let q = manage::download(&db, &data, "gets", "zzz", with).unwrap();
    assert_eq!(q.url, "https://gamebanana.com/dl/34", "the address comes from the file's id, never from the request");
    assert!(q.alternates.is_empty() && q.meta.replaces.is_none());
    says(manage::download(&db, &data, "gets", "zzz", QueueRequest { file_id: 0, ..ok.clone() }), "only from a GameBanana page");
    says(manage::download(&db, &data, "gets", "zzz", QueueRequest { local_path: Some("C:\\x.zip".into()), ..ok.clone() }), "only from a GameBanana page");
    says(manage::download(&db, &data, "gets", "zzz", QueueRequest { game: "gi".into(), ..ok }), "another game");
}

#[test]
fn ten_thousand_calls_change_five_things_a_second() {
    let mut p = Pace::default();
    let t = Instant::now();
    let went = (0..10_000).filter(|i| p.take("a-b", t + Duration::from_micros(*i * 90)).is_ok()).count();
    assert_eq!(went, 5, "0.9 seconds of calls");
    assert!(p.take("c-d", t).is_ok(), "another extension has a count of its own");
    assert!(p.take("a-b", t + Duration::from_secs(2)).is_ok());

    let b = Bed::new();
    b.install("floods", &["mods"], true);
    let a = b.id_of("Alpha");
    let (db, data) = (b.db.lock().unwrap(), b.data());
    let said = (0..60).filter_map(|_| manage::set_mods(&db, &data, "floods", "zzz", &["made-up".into()], true, false).err()).map(|e| e.to_string()).collect::<Vec<_>>();
    assert!(said.iter().any(|e| e.contains("Too many changes at once")), "refused calls count too");
    assert!(library::list(&db, "zzz").unwrap().iter().any(|m| m.id == a && m.enabled));
}

#[test]
fn a_page_key_works_once_and_for_its_own_package() {
    let k = new_page_key("wears").unwrap();
    assert_eq!(k.len(), 32);
    assert!(!page_key_ok("wears", "made-up"));
    assert!(page_key_ok("wears", &k));
    assert!(!page_key_ok("wears", &k), "used up");
    let k = new_page_key("wears").unwrap();
    assert!(!page_key_ok("other-one", &k), "a page of another package in the frame");
    assert!(!page_key_ok("wears", &k), "and it's used up by the try");
}

// ── made from an answer ──

fn answer(id: &str, abilities: &[&str]) -> BTreeMap<String, String> {
    BTreeMap::from([
        (MANIFEST.to_string(), pkg(id, abilities).to_string()),
        ("notes.html".to_string(), "<!doctype html>\n<link rel=\"stylesheet\" href=\"css/notes.css?x\"><p>hi</p><script src=\"notes.js\"></script>".to_string()),
        ("css/notes.css".to_string(), "p { color: var(--text); }".to_string()),
        ("notes.js".to_string(), "gachamod.ready.then(() => {});".to_string()),
    ])
}

#[test]
fn makes_a_package_from_an_answer() {
    let tmp = tempfile::tempdir().unwrap();
    let (db, data) = (Db::memory().unwrap(), tmp.path());
    let files = answer("fit-day", &["mods"]);
    assert_eq!(look(data, &Answer::Files(&files)).unwrap().id, "fit-day");
    assert!(list(&db, data).unwrap().is_empty(), "looking keeps nothing");
    let m = make(&db, data, &Answer::Files(&files), None, "pick an outfit a day").unwrap();
    assert!(m.extension.made && m.extension.linked && m.replaced.is_none());
    // nobody said yes yet
    assert!(!m.extension.enabled);
    assert_eq!(m.extension.pending, ["library", "manage:mods"]);
    says(page_file(&db, data, "fit-day", "notes.html"), "asks for more");
    set_enabled(&db, data, "fit-day", true, &["library".into(), "manage:mods".into()]).unwrap();
    assert!(page_file(&db, data, "fit-day", "notes.html").unwrap().is_some());
    let s = source(&db, data, "fit-day").unwrap();
    assert_eq!((s.files.len(), s.wishes), (4, vec!["pick an outfit a day".to_string()]));

    // the same id again is another package
    let two = make(&db, data, &Answer::Files(&files), None, "").unwrap();
    assert_eq!(two.extension.id, "fit-day-2");
    assert_eq!(two.extension.manifest.unwrap().id, "fit-day-2");

    // a change keeps the id, the yes and Undo, and asks only for what's new
    let c = make(&db, data, &Answer::Files(&answer("renamed-by-ai", &["mods", "options"])), Some("fit-day"), "and set options").unwrap();
    assert_eq!((c.extension.id.as_str(), c.extension.enabled), ("fit-day", false));
    assert_eq!(c.extension.pending, ["manage:options"]);
    assert_eq!(source(&db, data, "fit-day").unwrap().wishes.len(), 2);
    let back = restore(&db, data, &c.replaced.unwrap()).unwrap();
    assert!(back.extension.enabled && back.extension.pending.is_empty());

    // removing waits in the trash like any other
    let key = remove(&db, data, "fit-day").unwrap().unwrap();
    assert_eq!(list(&db, data).unwrap().len(), 1);
    assert!(restore(&db, data, &key).unwrap().extension.enabled);
    // only made ones are read or changed this way
    let dev = tmp.path().join("dev");
    write(&dev, &pkg("dev-pkg", &[]));
    link_folder(&db, data, &dev, &[]).unwrap();
    says(source(&db, data, "dev-pkg"), "wasn't made here");
    says(make(&db, data, &Answer::Files(&files), Some("dev-pkg"), ""), "wasn't made here");
}

#[test]
fn an_answer_is_checked_like_a_package() {
    let tmp = tempfile::tempdir().unwrap();
    let no = |change: &dyn Fn(&mut BTreeMap<String, String>), words: &str| {
        let mut f = answer("fit-day", &["mods"]);
        change(&mut f);
        says(look(tmp.path(), &Answer::Files(&f)), words);
    };
    let page = |html: &'static str| move |f: &mut BTreeMap<String, String>| { f.insert("notes.html".into(), html.into()); };
    no(&|f| { f.clear(); }, "no files");
    no(&|f| { f.remove(MANIFEST); }, "There's no extension.json in the answer");
    no(&|f| { f.insert(MANIFEST.into(), "{ not json".into()); }, "can't be read");
    no(&|f| { f.remove("notes.html"); }, "is missing from the package");
    no(&|f| { f.insert(MANIFEST.into(), pkg("fit-day", &["delete"]).to_string()); }, "isn't something permissions.manage can list");
    for bad in ["../out.js", "/abs.js", "C:/x.js", "a\\..\\..\\x.js", "con.js"] { no(&|f| { f.insert(bad.into(), "x".into()); }, "isn't a path inside the package"); }
    no(&|f| { f.insert("run.exe".into(), "MZ".into()); }, "can't have \"run.exe\"");
    no(&|f| { f.insert("run.bat".into(), "x".into()); }, "can't have \"run.bat\"");
    no(&|f| { f.insert("icon.png".into(), "iVBOR".into()); }, "can't be sent as text");
    no(&|f| { for i in 0..MAX_FILES { f.insert(format!("f{i}.txt"), String::new()); } }, "too big");
    no(&|f| { for i in 0..3 { f.insert(format!("f{i}.txt"), "x".repeat(24 * 1024 * 1024)); } }, "too big");
    // what the page's rules block without a word
    no(&page("<script>go()</script>"), "a script written in the page");
    no(&page("<script type=\"module\">go()</script>"), "a script written in the page");
    no(&page("<button onclick=\"go()\">x</button>"), "onclick=\"...\" on a <button>");
    no(&page("<script src=\"https://cdn.example.com/x.js\"></script>"), "from the web");
    no(&page("<link rel=stylesheet href='//fonts.example.com/x'>"), "from the web");
    no(&page("<script src=\"app.js\"></script>"), "which isn't in the package");
    no(&page("<img src=\"/notes.js\">"), "which isn't in the package");
    // and what is fine
    let mut f = answer("fit-day", &["mods"]);
    f.insert("notes.html".into(), "<!-- <script>x</script> --><style>a>b{}</style><script type=\"application/json\">{}</script><img src=\"https://images.gamebanana.com/x.jpg\"><img src=data:,x><input one=1><script src='./notes.js#a' defer></script>".into());
    look(tmp.path(), &Answer::Files(&f)).unwrap();
    for junk in ["<", "<a", "<a b", "<a b=", "<a b='", "< >", "<é ö=ü>", "<script", "<!--", "<a =x>"] { f.insert("notes.html".into(), junk.into()); let _ = look(tmp.path(), &Answer::Files(&f)); }
    assert_eq!(fs::read_dir(staging(tmp.path())).unwrap().count(), 0, "nothing stays in staging");
}

#[test]
fn a_zip_answer_goes_the_same_way() {
    let tmp = tempfile::tempdir().unwrap();
    let db = Db::memory().unwrap();
    let zip = |name: &str, extra: &[(&str, &str)]| {
        let p = tmp.path().join(name);
        let mut w = zip::ZipWriter::new(fs::File::create(&p).unwrap());
        for (n, t) in answer("fit-day", &["mods"]).iter().map(|(n, t)| (format!("fit/{n}"), t.clone())).chain(extra.iter().map(|(n, t)| (n.to_string(), t.to_string()))) {
            w.start_file(n, zip::write::SimpleFileOptions::default()).unwrap();
            w.write_all(t.as_bytes()).unwrap();
        }
        w.finish().unwrap();
        p
    };
    let ok = zip("ok.zip", &[("fit/pic.png", "png"), ("__MACOSX/x", ""), ("fit/LICENSE", "MIT")]);
    let m = make(&db, tmp.path(), &Answer::Zip(&ok), None, "").unwrap();
    assert!(m.extension.made);
    assert_eq!(source(&db, tmp.path(), "fit-day").unwrap().others, ["LICENSE", "pic.png"]);
    // a change as text can't carry the picture, so it stays
    make(&db, tmp.path(), &Answer::Files(&answer("fit-day", &["mods"])), Some("fit-day"), "").unwrap();
    assert_eq!(source(&db, tmp.path(), "fit-day").unwrap().others, ["pic.png"]);
    says(look(tmp.path(), &Answer::Zip(&zip("a.zip", &[("fit/run.exe", "MZ")]))), "can't have \"fit/run.exe\"");
    says(look(tmp.path(), &Answer::Zip(&zip("b.zip", &[("fit/../../x.js", "x")]))), "isn't a path inside the package");
    let not = tmp.path().join("c.zip");
    fs::write(&not, "hello").unwrap();
    says(look(tmp.path(), &Answer::Zip(&not)), "isn't a package");
}

/// What a chatbot learns from has to pass itself: the guide's full example, and the packages that act on mods.
#[test]
fn the_guide_and_the_examples_check_out() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let guide = fs::read_to_string(repo.join("docs/extensions.md")).unwrap().replace("\r\n", "\n");
    let files: BTreeMap<String, String> = ["extension.json", "wear.html", "wear.js"].iter().map(|name| {
        let (_, rest) = guide.split_once(&format!("\n`{name}`\n\n```")).unwrap_or_else(|| panic!("{name} isn't in the guide"));
        let (_, code) = rest.split_once('\n').unwrap();
        (name.to_string(), code.split_once("\n```").unwrap().0.to_string())
    }).collect();
    let tmp = tempfile::tempdir().unwrap();
    let m = look(tmp.path(), &Answer::Files(&files)).unwrap();
    assert_eq!(m.permissions.manage, ["mods"]);
    // every ability and every manifest field is in the guide
    for word in ABILITIES { assert!(guide.contains(&format!("| `manage: \"{word}\"` |")), "{word}"); }
    for e in fs::read_dir(repo.join("extensions-repo/packages")).unwrap().flatten() {
        let mut files = BTreeMap::new();
        for f in fs::read_dir(e.path()).unwrap().flatten() { files.insert(f.file_name().to_string_lossy().into_owned(), fs::read_to_string(f.path()).unwrap()); }
        look(tmp.path(), &Answer::Files(&files)).unwrap_or_else(|err| panic!("{}: {err}", e.path().display()));
    }
}

/// Answers from a chatbot, checked by the real thing: `GACHAMOD_ANSWERS=<folder of .json> cargo test ... -- --ignored`.
#[test]
#[ignore]
fn answers_check_out() {
    let dir = std::env::var("GACHAMOD_ANSWERS").unwrap();
    for e in fs::read_dir(dir).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json")) {
        #[derive(serde::Deserialize)]
        struct Reply { files: BTreeMap<String, String> }
        let tmp = tempfile::tempdir().unwrap();
        let said = match serde_json::from_str::<Reply>(&fs::read_to_string(e.path()).unwrap()) {
            Ok(r) => look(tmp.path(), &Answer::Files(&r.files)).map_or_else(|e| format!("NO  {e}"), |m| format!("ok  {} {} {:?}", m.id, m.version, keys(&m.permissions, &m.needs))),
            Err(e) => format!("NO  not the JSON asked for: {e}"),
        };
        println!("{}: {said}", e.file_name().to_string_lossy());
    }
}
