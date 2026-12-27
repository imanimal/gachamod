//! Each profile's own mod options in a running game (options.rs). `Loader` does with gachamod's files what the real one does with these
//! lines: read them at a load, run the list every frame, write every kept value at a save.
use super::reload_tests::{game_starts, Tree};
use super::*;
use crate::db::Shared;
use crate::devtools::reload_requests;
use crate::profiles;

const MOD: &str = "[Constants]\nglobal persist $hat = 0\nglobal persist $clock = 0\nglobal $now = 0\n\n[TextureOverrideBody]\nhash = 0011aabb\nib = ResourceIB\ndrawindexed = auto\n";

#[derive(Default)]
struct Loader { v: BTreeMap<String, f64>, kept: HashSet<String>, lists: HashMap<String, Vec<String>> }

impl Loader {
    fn load(t: &Tree) -> Self {
        let mut g = Loader::default();
        for e in walkdir::WalkDir::new(&t.mods).into_iter().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "ini")) {
            let rel = e.path().strip_prefix(t.mods.parent().unwrap()).unwrap().to_string_lossy().replace('/', "\\").to_lowercase();
            if rel.split('\\').any(|p| p.starts_with("disabled")) { continue; }
            let text = std::fs::read_to_string(e.path()).unwrap();
            let ns = text.lines().find_map(|l| l.trim().strip_prefix("namespace = ")).map_or(rel, |n| n.trim().to_lowercase());
            let mut at = String::new();
            for l in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with(';')) {
                if let Some(s) = l.strip_prefix('[') { at = format!("{ns}\\{}", s.trim_end_matches(']').to_lowercase()); continue; }
                if let Some((name, v)) = l.strip_prefix("global ").and_then(|l| l.split_once('=')) {
                    let (keeps, name) = name.trim().strip_prefix("persist ").map_or((false, name.trim()), |n| (true, n.trim()));
                    let name = format!("{ns}\\{}", name.trim_start_matches('$').to_lowercase());
                    if keeps { g.kept.insert(name.clone()); }
                    g.v.insert(name, v.trim().parse().unwrap());
                } else { g.lists.entry(at.clone()).or_default().push(l.to_string()); }
            }
        }
        for l in std::fs::read_to_string(t.root.join("ZZMI").join("d3dx_user.ini")).unwrap_or_default().lines() {
            let Some((n, v)) = l.strip_prefix("$\\").and_then(|l| l.split_once('=')) else { continue };
            if g.kept.contains(n.trim()) { g.v.insert(n.trim().into(), v.trim().parse().unwrap()); }
        }
        g.frame();
        g
    }
    /// A name as an expression or an assignment in `ns` finds it. An expression knows letters, digits, `_`, `\` and `.` only.
    fn find(&self, ns: &str, name: &str, reads: bool) -> String {
        let n = name.trim().trim_start_matches('$').trim_start_matches('\\').to_lowercase();
        assert!(!reads || n.chars().all(|c| c.is_ascii_alphanumeric() || "_\\.".contains(c)), "the loader can't read {name}");
        let near = format!("{ns}\\{n}");
        if !name.trim().starts_with("$\\") && self.v.contains_key(&near) { return near; }
        assert!(self.v.contains_key(&n), "the loader doesn't know {name} in {ns}");
        n
    }
    fn value(&self, ns: &str, s: &str) -> f64 { s.trim().parse().unwrap_or_else(|_| self.v[&self.find(ns, s, true)]) }
    fn run(&mut self, list: &str) {
        let ns = list.rsplit_once('\\').unwrap().0.to_string();
        let mut open: Vec<bool> = Vec::new();
        for l in self.lists.get(list).unwrap_or_else(|| panic!("no {list}")).clone() {
            if let Some(c) = l.strip_prefix("if ") {
                let yes = open.iter().all(|o| *o) && c.split(" && ").all(|c| {
                    let (eq, (a, b)) = c.split_once(" == ").map(|p| (true, p)).unwrap_or_else(|| (false, c.split_once(" != ").unwrap()));
                    (self.value(&ns, a) == self.value(&ns, b)) == eq
                });
                open.push(yes);
            } else if l == "endif" { open.pop().unwrap(); }
            else if open.iter().all(|o| *o) {
                if let Some(r) = l.strip_prefix("run = CommandList\\") {
                    let (n, s) = r.rsplit_once('\\').unwrap();
                    self.run(&format!("{}\\commandlist{}", n.to_lowercase(), s.to_lowercase()));
                } else {
                    let (n, v) = l.split_once('=').unwrap();
                    let (to, v) = (self.find(&ns, n, false), self.value(&ns, v));
                    self.v.insert(to, v);
                }
            }
        }
    }
    fn frame(&mut self) { if self.lists.contains_key("gachamod\\live\\commandlistgachamodoptions") { self.run("gachamod\\live\\commandlistgachamodoptions"); } }
    /// The app's message arrives: this profile is in use.
    fn told(&mut self, id: i64) { self.v.insert("gachamod\\live\\prof".into(), id as f64); self.frame(); }
    fn save(&self, t: &Tree) {
        let s: String = self.kept.iter().map(|n| format!("$\\{n} = {}\r\n", self.v[n])).collect();
        std::fs::write(t.root.join("ZZMI").join("d3dx_user.ini"), format!("; AUTOMATICALLY GENERATED FILE - DO NOT EDIT\r\n[Constants]\r\n{s}")).unwrap();
    }
    fn hat(&mut self, m: &str) -> &mut f64 { self.v.get_mut(&format!("mods\\ellen joe\\{m}\\mod.ini\\hat")).unwrap() }
}

/// Two mods, Maid in both profiles, Bunny in A only. A is in use, and its hat is 1; B's is 2.
fn two(tag: &str) -> (Tree, Shared, i64, i64) {
    let t = Tree::new(tag);
    t.add("Ellen Joe/Maid - Bottom Heavy (v2)", MOD);
    t.add("Ellen Joe/Bunny", MOD);
    let db = t.db();
    let by = t.live(&db);
    let maid = by["Maid - Bottom Heavy (v2)"].clone();
    let d = db.lock().unwrap();
    crate::library::set_enabled(&d, "zzz", &[maid.clone()], true).unwrap();
    let a = profiles::list(&d, "zzz").unwrap()[0].id;
    let b = profiles::create(&d, "zzz", "B", Some(a)).unwrap().id;
    drop(d);
    let user = t.root.join("ZZMI").join("d3dx_user.ini");
    let line = |v: u32| std::fs::write(&user, format!("[Constants]\r\n$\\mods\\ellen joe\\{MAID}\\mod.ini\\hat = {v}\r\n")).unwrap();
    line(1);
    profiles::activate(&db.lock().unwrap(), b).unwrap();
    line(2);
    profiles::activate(&db.lock().unwrap(), a).unwrap();
    (t, db, a, b)
}
const MAID: &str = "maid - bottom heavy (v2)";
fn reloads(db: &Shared) -> bool { crate::devtools::reload_owed("zzz") || crate::devtools::changes_wait("zzz") || !reload_requests().is_empty() && db.lock().is_ok() }
fn own(db: &Shared, id: i64) -> String {
    profiles::options(&db.lock().unwrap(), id).into_values().flatten().find(|v| v.var == "hat").map(|v| v.value).unwrap_or_default()
}

#[test]
fn a_switch_brings_the_profiles_own_options_at_once() {
    let (t, db, a, b) = two("options-switch");
    let mut game = Loader::load(&t);
    game_starts(&db);
    assert_eq!(*game.hat(MAID), 1.0);
    for (id, hat) in [(b, 2.0), (a, 1.0), (b, 2.0)] {
        let r = profiles::activate(&db.lock().unwrap(), id).unwrap();
        assert!(r.change.notes.is_empty(), "{:?}", r.change.notes);
        game.told(id);
        assert_eq!(*game.hat(MAID), hat);
    }
    assert!(!reloads(&db), "nothing to load");
}

#[test]
fn a_toggle_of_the_last_second_stays_with_its_profile() {
    let (t, db, a, b) = two("options-toggle");
    let mut game = Loader::load(&t);
    game_starts(&db);
    // set in A, and nothing saved before the switch
    *game.hat(MAID) = 5.0;
    profiles::activate(&db.lock().unwrap(), b).unwrap();
    game.told(b);
    *game.hat(MAID) = 7.0;
    game.save(&t);
    profiles::values_saved(&db.lock().unwrap(), "zzz");
    assert_eq!((own(&db, a), own(&db, b)), ("5".into(), "7".into()));
    profiles::activate(&db.lock().unwrap(), a).unwrap();
    game.told(a);
    assert_eq!(*game.hat(MAID), 5.0);
    // the game closes in A: B's still count at the next start, whichever is in use then
    game.save(&t);
    crate::launch::TEST_RUNNING.with(|r| r.set(false));
    crate::library::game_closed(&db.lock().unwrap(), "zzz");
    profiles::activate(&db.lock().unwrap(), b).unwrap();
    assert_eq!(*Loader::load(&t).hat(MAID), 7.0);
    profiles::activate(&db.lock().unwrap(), a).unwrap();
    assert_eq!(*Loader::load(&t).hat(MAID), 5.0);
}

#[test]
fn nothing_is_said_when_the_options_are_the_same() {
    let (t, db, a, b) = two("options-same");
    // a game that has none of this yet (it started before an update), and both profiles with the same hat. What a mod counts by itself differs
    let d = db.lock().unwrap();
    for (id, clock) in [(a, "3.5"), (b, "8.25")] {
        for m in profiles::options(&d, id).into_keys().collect::<Vec<_>>() {
            for (var, value) in [("hat", "1"), ("clock", clock)] { profiles::set_option(&d, id, &m, &crate::ini::VarValue { ini: "mod.ini".into(), var: var.into(), value: value.into() }); }
        }
    }
    drop(d);
    let game = Loader::load(&t);
    game.save(&t);
    crate::launch::TEST_RUNNING.with(|r| r.set(true));
    assert!(options::missing(&db.lock().unwrap(), "zzz", b, Some(a)).iter().all(|o| !o.name.ends_with("\\hat")));
}

#[test]
fn a_game_without_the_newest_values_takes_them_with_one_load() {
    let (t, db, a, b) = two("options-load");
    let mut game = Loader::load(&t);
    game_starts(&db);
    game.save(&t);
    // an older version of the profile that isn't in use was put back meanwhile: its hat is 9
    let d = db.lock().unwrap();
    let maid = profiles::options(&d, b).into_keys().next().unwrap();
    profiles::set_option(&d, b, &maid, &crate::ini::VarValue { ini: "mod.ini".into(), var: "hat".into(), value: "9".into() });
    assert!(options::renew(&d, "zzz", Vec::new()));
    profiles::activate(&d, b).unwrap();
    drop(d);
    assert!(reloads(&db), "the game can't know it");
    // the loader saves, then reads everything again
    *game.hat(MAID) = 4.0;
    game.save(&t);
    let mut game = Loader::load(&t);
    note_loaded(&db.lock().unwrap(), "zzz");
    assert_eq!(*game.hat(MAID), 9.0);
    game.save(&t);
    profiles::values_saved(&db.lock().unwrap(), "zzz");
    assert!(load(&db.lock().unwrap(), "zzz").once.is_empty());
    // from here on it switches by itself, and the value isn't set a second time
    *game.hat(MAID) = 6.0;
    game.frame();
    assert_eq!(*game.hat(MAID), 6.0);
    profiles::activate(&db.lock().unwrap(), a).unwrap();
    game.told(a);
    assert_eq!(*game.hat(MAID), 1.0);
}

#[test]
fn a_profile_made_while_the_game_runs_keeps_its_own_options() {
    let (t, db, a, b) = two("options-new");
    let mut game = Loader::load(&t);
    game_starts(&db);
    *game.hat(MAID) = 3.0;
    // a copy of the one in use goes on with what is set, saved or not
    let new = profiles::create(&db.lock().unwrap(), "zzz", "New", Some(a)).unwrap().id;
    let go = |game: &mut Loader, id: i64| { profiles::activate(&db.lock().unwrap(), id).unwrap(); game.told(id); };
    go(&mut game, new);
    assert_eq!(*game.hat(MAID), 3.0);
    *game.hat(MAID) = 8.0;
    for (id, hat) in [(a, 3.0), (b, 2.0), (new, 8.0), (a, 3.0)] { go(&mut game, id); assert_eq!(*game.hat(MAID), hat, "{id}"); }
    game.save(&t);
    profiles::values_saved(&db.lock().unwrap(), "zzz");
    assert_eq!((own(&db, a), own(&db, b), own(&db, new)), ("3".into(), "2".into(), "8".into()));
    assert!(!reloads(&db));
}

#[test]
fn the_files_are_only_there_while_two_profiles_share_a_mod() {
    let (t, db, _, b) = two("options-files");
    let ours = || std::fs::read_dir(t.mods.join(DIR)).unwrap().flatten().filter(|e| options::is_file(&e.file_name().to_string_lossy())).count();
    assert_eq!(ours(), 1, "Maid is on, Bunny in neither");
    let d = db.lock().unwrap();
    let bunny = crate::library::list(&d, "zzz").unwrap().into_iter().find(|m| m.name == "Bunny").unwrap().id;
    profiles::set_mods(&d, b, &[bunny], true).unwrap();
    assert_eq!(ours(), 2);
    profiles::delete(&d, b).unwrap();
    assert!(options::renew(&d, "zzz", Vec::new()));
    assert_eq!(ours(), 0, "one profile has nothing to switch");
    // values that change ask for no reload
    let live = std::fs::read_to_string(t.mods.join(DIR).join("live.ini")).unwrap();
    assert!(!options::steady(&live).contains("$ostamp !="));
}

/// Whatever the player and the game do, a profile's hats are the ones set in it.
#[test]
fn every_profile_keeps_its_hats_through_any_evening() { for seed in [1, 6, 9] { evening(seed); } }

#[test]
#[ignore]
fn every_profile_keeps_its_hats_for_200_evenings() { std::thread::scope(|s| for i in 0..10u64 { s.spawn(move || for seed in 0..20 { evening(1000 + i * 20 + seed); }); }); }

fn evening(seed: u64) {
    let mut r = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut dice = move |n: u64| { r ^= r << 13; r ^= r >> 7; r ^= r << 17; r % n };
    let t = Tree::new("options-evening");
    let cast = [("Ellen Joe", "Maid (long) - v2"), ("Jane Doe", "Rat"), ("Belle", "Apron & Coat")];
    for (c, m) in cast { t.add(&format!("{c}/{m}"), &MOD.replace("0011aabb", &format!("0011aa{:02x}", m.len()))); }
    let db = t.db();
    let by = t.live(&db);
    let path = |m: usize| format!("mods\\{}\\{}\\mod.ini\\hat", cast[m].0.to_lowercase(), cast[m].1.to_lowercase());
    // three profiles, each with two or three of the mods
    let home = profiles::list(&db.lock().unwrap(), "zzz").unwrap()[0].id;
    let mut ids = vec![home];
    let mut on: HashMap<i64, Vec<usize>> = HashMap::new();
    for n in ["Two", "Three"] { ids.push(profiles::create(&db.lock().unwrap(), "zzz", n, Some(home)).unwrap().id); }
    for (i, id) in ids.iter().enumerate() {
        let l: Vec<usize> = (0..3).filter(|m| i == 0 || *m != i).collect();
        let d = db.lock().unwrap();
        profiles::set_mods(&d, *id, &by.values().cloned().collect::<Vec<_>>(), false).unwrap();
        profiles::set_mods(&d, *id, &l.iter().map(|m| by[cast[*m].1].clone()).collect::<Vec<_>>(), true).unwrap();
        on.insert(*id, l);
    }
    // what each hat has to be, now and as the game saved it last
    let mut truth: HashMap<(i64, usize), f64> = HashMap::new();
    let (mut used, mut game, mut count) = (home, Loader::load(&t), 0.0);
    game_starts(&db);
    game.save(&t);
    let mut safe = truth.clone();
    let mut steps: Vec<String> = Vec::new();
    // (a message on its way: the game still has this profile)
    let mut has = home;
    for _ in 0..80 {
        match dice(12) {
            0..=3 => {
                let l = &on[&has];
                let m = l[dice(l.len() as u64) as usize];
                count += 1.0;
                game.v.insert(path(m), count);
                truth.insert((has, m), count);
                steps.push(format!("hat {m} = {count} in {has}"));
            }
            4..=6 => {
                used = ids[dice(3) as usize];
                steps.push(format!("switch to {used}"));
                profiles::activate(&db.lock().unwrap(), used).unwrap();
                let asks = load(&db.lock().unwrap(), "zzz").once;
                assert!(asks.is_empty(), "a reload for {asks:?}, seed {seed}, after {steps:#?}");
                if dice(3) != 0 { game.told(used); has = used; } else { steps.push("not heard yet".into()); }
            }
            7 => { game.told(used); has = used; steps.push("heard".into()); }
            8 | 9 => {
                std::thread::sleep(std::time::Duration::from_millis(3));
                game.save(&t);
                safe = truth.clone();
                steps.push("save".into());
                profiles::values_saved(&db.lock().unwrap(), "zzz");
            }
            10 => {
                steps.push("reload".into());
                std::thread::sleep(std::time::Duration::from_millis(3));
                game.save(&t);
                safe = truth.clone();
                game = Loader::load(&t);
                has = used;
                note_loaded(&db.lock().unwrap(), "zzz");
            }
            _ => {
                let crash = dice(2) == 0;
                steps.push(format!("the game closes{}", if crash { " with a crash" } else { "" }));
                if crash { truth = safe.clone(); } else { std::thread::sleep(std::time::Duration::from_millis(3)); game.save(&t); }
                crate::launch::TEST_RUNNING.with(|r| r.set(false));
                crate::library::game_closed(&db.lock().unwrap(), "zzz");
                for _ in 0..dice(3) {
                    used = ids[dice(3) as usize];
                    steps.push(format!("switch to {used} while closed"));
                    profiles::activate(&db.lock().unwrap(), used).unwrap();
                }
                game = Loader::load(&t);
                has = used;
                game_starts(&db);
                game.save(&t);
                safe = truth.clone();
                steps.push("and starts".into());
            }
        }
        for m in &on[&has] {
            let want = truth.get(&(has, *m)).copied();
            assert!(want.is_none_or(|w| w == game.v[&path(*m)]), "hat {m} is {} in {has} instead of {want:?}, seed {seed}, after {steps:#?}", game.v[&path(*m)]);
        }
    }
}

/// The files of this for the real loader: `GACHAMOD_HOST=<folder>` gets them, and work/build/onscreen/tools/options_host.py plays them.
#[test]
#[ignore]
fn files_for_the_real_loader() {
    let Some(out) = std::env::var_os("GACHAMOD_HOST").map(PathBuf::from) else { return };
    let (t, db, a, b) = two("options-host");
    for m in ["Maid - Bottom Heavy (v2)", "Bunny"] {
        t.add(&format!("Ellen Joe/{m}"), &format!("{MOD}\n[KeyHat]\nkey = no_modifiers H\ntype = cycle\n$hat = 0, 1, 2, 3, 4, 5, 6, 7, 8\n"));
    }
    assert!(options::renew(&db.lock().unwrap(), "zzz", Vec::new()));
    let _ = std::fs::remove_dir_all(out.join("Mods"));
    for e in walkdir::WalkDir::new(&t.mods).into_iter().flatten().filter(|e| e.file_type().is_file()) {
        let to = out.join("Mods").join(e.path().strip_prefix(&t.mods).unwrap());
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::copy(e.path(), to).unwrap();
    }
    std::fs::copy(t.root.join("ZZMI").join("d3dx_user.ini"), out.join("d3dx_user.ini")).unwrap();
    std::fs::write(out.join("profiles.txt"), format!("{a} {b} {}", b + 1)).unwrap();
}
