//! The one-time rewrite of live mods after an update of gachamod, on a copy of a real library (inis, database). Never on
//! the real one: `GACHAMOD_REAL` names a copy, and nothing outside it is opened.
//!   GACHAMOD_REAL=<copy> cargo test -p gacha-core --lib -- --ignored --nocapture live::real_tests
//! work/build/onscreen/tools/mklib.py makes the copy.

use super::*;
use crate::db::Shared;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Files = BTreeMap<String, Vec<u8>>;

fn copy() -> Option<PathBuf> { std::env::var_os("GACHAMOD_REAL").map(PathBuf::from).filter(|p| p.join("data").join("gachamod.sqlite").is_file()) }
fn mods_of(root: &Path) -> PathBuf { root.join("XXMI Launcher").join("ZZMI").join("Mods") }
fn open(root: &Path) -> Shared {
    draw_later();
    let db = Db::open(&root.join("data").join("gachamod.sqlite")).unwrap();
    let mods = crate::games::mods_dir(&db, "zzz").unwrap();
    assert!(mods.starts_with(root), "the database points outside the copy: {}", mods.display());
    Arc::new(Mutex::new(db))
}
fn files(dir: &Path) -> Files {
    fn walk(top: &Path, d: &Path, out: &mut Files) {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() { walk(top, &p, out); } else { out.insert(p.strip_prefix(top).unwrap().to_string_lossy().replace('\\', "/"), std::fs::read(&p).unwrap()); }
        }
    }
    let mut out = Files::new();
    walk(dir, dir, &mut out);
    out
}
/// Files of the mods themselves, without gachamod's own folder.
fn of_mods(f: &Files) -> Files { f.iter().filter(|(k, _)| !k.starts_with(DIR)).map(|(k, v)| (k.clone(), v.clone())).collect() }
fn differ<'a>(a: &'a Files, b: &'a Files) -> Vec<&'a str> { a.keys().chain(b.keys()).collect::<std::collections::BTreeSet<_>>().into_iter().filter(|k| a.get(*k) != b.get(*k)).map(String::as_str).collect() }
fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() { let (p, t) = (e.path(), to.join(e.file_name())); if p.is_dir() { copy_tree(&p, &t); } else { std::fs::copy(&p, &t).unwrap(); } }
}
/// A copy of the copy, its paths and all, beside it: a test changes that one.
fn second(from: &Path, tag: &str) -> PathBuf {
    let work = from.with_file_name(format!("{}{tag}", from.file_name().unwrap().to_string_lossy()));
    let _ = std::fs::remove_dir_all(&work);
    copy_tree(from, &work);
    let c = rusqlite::Connection::open(work.join("data").join("gachamod.sqlite")).unwrap();
    let (a, b) = (format!("{}\\", from.display()), format!("{}\\", work.display()));
    for (t, col) in [("mods", "data"), ("game_paths", "importer_dir"), ("game_paths", "mods_dir"), ("game_paths", "game_dir")] {
        for (x, y) in [(a.clone(), b.clone()), (a.replace('\\', "\\\\"), b.replace('\\', "\\\\")), (a.replace('\\', "/"), b.replace('\\', "/"))] {
            c.execute(&format!("UPDATE {t} SET {col} = replace({col}, ?1, ?2) WHERE {col} IS NOT NULL"), [&x, &y]).unwrap();
        }
    }
    work
}
fn tells(t: &str) -> usize { t.lines().filter(|l| [SEEN, NEAR_AT, NEAR].iter().any(|s| l.trim().starts_with(s))).count() }

#[test]
#[ignore]
fn an_update_rewrites_a_real_library_once() {
    let Some(from) = copy() else { return };
    let root = second(&from, "u");
    let mods = mods_of(&root);
    let first = of_mods(&files(&mods));

    // what is on in each profile, and now, as the database has it before gachamod's new version has looked
    let sets = |root: &Path| {
        let c = rusqlite::Connection::open(root.join("data").join("gachamod.sqlite")).unwrap();
        let mut st = c.prepare("SELECT p.id, m.id FROM profiles p JOIN profile_mods pm ON pm.profile_id = p.id AND pm.enabled = 1 JOIN mods m ON m.id = pm.mod_id WHERE p.game = 'zzz'").unwrap();
        let mut out: BTreeMap<i64, std::collections::BTreeSet<String>> = BTreeMap::new();
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))).unwrap().flatten() { out.entry(r.0).or_default().insert(r.1); }
        out
    };
    let on_now = |db: &Shared| crate::library::list(&db.lock().unwrap(), "zzz").unwrap().into_iter().filter(|m| m.enabled).map(|m| m.id).collect::<std::collections::BTreeSet<String>>();
    let name = |db: &Shared, id: &str| crate::library::get(&db.lock().unwrap(), "zzz", id).map_or_else(|_| id.to_string(), |m| m.name);
    // where each character's mods stand, by group
    let stand = |db: &Shared| -> BTreeMap<String, String> {
        let d = db.lock().unwrap();
        load(&d, "zzz").groups.iter().flat_map(|g| g.slots.iter().filter_map(|s| crate::library::get(&d, "zzz", &s.mod_id).ok().map(|m| (m, g.solo, g.active == s.slot))).collect::<Vec<_>>())
            .filter(|(m, ..)| !solo_kind(m)).map(|(m, solo, shows)| (format!("{} / {} ({})", m.character.clone().unwrap_or_default(), m.name, &m.id[..4]), format!("{}{}", if solo { "beside" } else { "page" }, if shows { ", shows" } else { "" }))).collect()
    };
    let stood = stand(&open(&root));
    let profiles_before = sets(&root);
    let was_on = on_now(&open(&root));
    let was_at = places(&open(&root).lock().unwrap(), "zzz");

    // with the game open: nothing of the mods is written
    crate::launch::TEST_RUNNING.with(|r| r.set(true));
    let db = open(&root);
    crate::library::scan(&db, "zzz").unwrap();
    assert_eq!(differ(&first, &of_mods(&files(&mods))), Vec::<&str>::new(), "written while the game was open");
    crate::launch::TEST_RUNNING.with(|r| r.set(false));

    let backups_before = crate::backups::list(&db.lock().unwrap(), Some("zzz"), None).unwrap().len();
    let live = groups_by_mod(&db.lock().unwrap(), "zzz").len();
    let at = Instant::now();
    crate::library::scan(&db, "zzz").unwrap();
    let took = at.elapsed();
    let after = of_mods(&files(&mods));
    let changed = differ(&first, &after);
    // a skin that went to its character's page has another number in its gates
    let moved: Vec<String> = {
        let d = db.lock().unwrap();
        let now = places(&d, "zzz");
        now.iter().filter(|(id, at)| was_at.get(*id).is_some_and(|w| w != *at)).filter_map(|(id, _)| crate::library::get(&d, "zzz", id).ok()).map(|m| m.rel_path).collect()
    };
    let (mut gone, mut new, mut near) = (0, 0, 0);
    for f in &changed {
        let (a, b) = (to_text(first.get(*f).unwrap_or_else(|| panic!("a new file: {f}"))), to_text(after.get(*f).unwrap_or_else(|| panic!("a file is gone: {f}"))));
        let moved = moved.iter().any(|d| f.starts_with(d.as_str()));
        assert!(moved || same_but_tells(&a, &b), "{f} changed in more than the lines that say who is on screen");
        assert_eq!(unwrap(&a), unwrap(&b), "{f}: without gachamod's lines it isn't the same");
        gone += tells(&a).saturating_sub(tells(&b));
        new += tells(&b).saturating_sub(tells(&a));
        near += b.matches(NEAR).count();
    }
    let list = crate::backups::list(&db.lock().unwrap(), Some("zzz"), None).unwrap();
    let made: Vec<_> = list.iter().take(list.len() - backups_before).cloned().collect();
    println!("live mods {live}; rewritten: {} mods, {} files in {took:?}; lines taken out {gone}, put in {new}, waiting for a second one {near}", made.len(), changed.len());
    assert!(made.iter().all(|b| crate::backups::folder(&db.lock().unwrap(), &b.id).starts_with(root.join("data"))), "a copy lies where the loader looks");

    // a second scan, and a second start: nothing
    crate::library::scan(&db, "zzz").unwrap();
    drop(db);
    let db = open(&root);
    on_start(&db.lock().unwrap());
    crate::library::scan(&db, "zzz").unwrap();
    assert_eq!(differ(&after, &of_mods(&files(&mods))), Vec::<&str>::new(), "the second start wrote again");
    assert_eq!(crate::backups::list(&db.lock().unwrap(), Some("zzz"), None).unwrap().len(), list.len());

    let stands = stand(&db);
    for (m, now) in &stands { if stood.get(m) != Some(now) { println!("moved: {m}: {:?} -> {now}", stood.get(m)); } }
    for (m, now) in stands.iter().filter(|(m, now)| now.starts_with("beside") || m.starts_with("Vivian") || m.starts_with("Sunbringer")) { println!("stands: {m}: {now}"); }
    // the same mods are on in every profile, and now
    assert_eq!(sets(&root), profiles_before, "a profile changed");
    assert_eq!(on_now(&db), was_on, "other mods are on");
    let used = crate::profiles::list(&db.lock().unwrap(), "zzz").unwrap().into_iter().find(|p| p.active).unwrap().id;
    // and each profile turns on what it lists: no more, no less (a library live mods use stays, and says so)
    for id in profiles_before.keys().copied().chain([used]) {
        let want = sets(&root)[&id].clone();
        crate::profiles::activate(&db.lock().unwrap(), id).unwrap();
        let stays: std::collections::BTreeSet<String> = crate::profiles::stays_on(&db, id).unwrap().into_iter().map(|s| s.mod_id).collect();
        let on = on_now(&db);
        let (more, less): (Vec<_>, Vec<_>) = (on.difference(&want).filter(|i| !stays.contains(*i)).map(|i| name(&db, i)).collect(), want.difference(&on).map(|i| name(&db, i)).collect());
        println!("profile {id}: {} mods listed, {} on, more {more:?}, missing {less:?}", want.len(), on.len());
        assert!(more.is_empty() && less.is_empty());
    }
    let libraries: std::collections::BTreeSet<String> = crate::profiles::stays_on(&db, used).unwrap().into_iter().map(|s| s.mod_id).collect();
    for (id, was) in &profiles_before {
        let now = sets(&root)[id].clone();
        assert!(was.is_subset(&now) && now.difference(was).all(|i| libraries.contains(i)), "profile {id} changed by switching around");
    }
    // the switching may have renamed folders; the files' bytes are the mods' own
    let after_profiles = of_mods(&files(&mods));
    assert_eq!(after_profiles.len(), after.len());

    // two new mods arrive with their folders on and join by themselves: one for the parts of a skin that shows, one for
    // parts no mod of the character has. Nothing else goes on or off, in no profile
    let (on_before, sets_before) = (on_now(&db), sets(&root));
    let (shown, page) = {
        let d = db.lock().unwrap();
        let store = load(&d, "zzz");
        let g = store.groups.iter().find(|g| !g.solo && g.active != 0).unwrap().clone();
        (crate::library::get(&d, "zzz", &g.slots.iter().find(|s| s.slot == g.active).unwrap().mod_id).unwrap(), g)
    };
    let beside = Path::new(&shown.path).parent().unwrap().to_path_buf();
    let (same, other) = (beside.join("ZZ same parts"), beside.join("ZZ other parts"));
    copy_tree(Path::new(&shown.path), &same);
    for e in std::fs::read_dir(&same).unwrap().flatten() { if e.file_name().to_string_lossy().starts_with('.') { std::fs::remove_file(e.path()).unwrap(); } }
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join("mod.ini"), "[TextureOverrideNew]\nhash = f0f0f0f1\nib = ResourceIB\ndrawindexed = auto\n[ResourceIB]\n").unwrap();
    crate::library::scan(&db, "zzz").unwrap();
    let by_name = |n: &str| crate::library::list(&db.lock().unwrap(), "zzz").unwrap().into_iter().find(|m| m.name.contains(n)).unwrap();
    let (s, o) = (by_name("ZZ same"), by_name("ZZ other"));
    println!("joined for {} ({}): same parts on {} standby {}, other parts on {}, characters {:?} {:?}", page.character, shown.name, s.enabled, s.standby, o.enabled, s.character, o.character);
    assert_eq!((&s.character, &o.character), (&shown.character, &shown.character));
    assert!(!s.enabled && s.standby && o.enabled);
    let mut want = on_before.clone();
    want.insert(o.id.clone());
    assert_eq!(on_now(&db), want, "something else went on or off");
    for (id, was) in &sets_before {
        let mut was = was.clone();
        if *id == used { was.insert(o.id.clone()); }
        assert_eq!(sets(&root)[id], was, "profile {id}");
    }
    for id in [&s.id, &o.id] { let path = crate::library::get(&db.lock().unwrap(), "zzz", id).unwrap().path; std::fs::remove_dir_all(path).unwrap(); }
    crate::library::scan(&db, "zzz").unwrap();
    assert_eq!(on_now(&db), on_before);

    // the copies put every byte back
    for b in &made { crate::backups::restore(&db.lock().unwrap(), &b.id).unwrap(); }
    assert_eq!(differ(&first, &of_mods(&files(&mods))), Vec::<&str>::new(), "Undo doesn't give the old bytes");
    crate::library::scan(&db, "zzz").unwrap();

    // switching in game off: the mods without gachamod's lines
    set_all(&db.lock().unwrap(), "zzz", false).unwrap();
    let off = files(&mods);
    let (mut same, mut order, mut left) = (0, 0, 0);
    for (f, old) in first.iter().filter(|(f, b)| f.ends_with(".ini") && to_text(b).contains("; gachamod:")) {
        // folders are named DISABLED again or not: go by the path without that
        let bare = |p: &str| {
            let (dir, file) = p.rsplit_once('/').unwrap_or(("", p));
            format!("{}/{file}", dir.split('/').map(|s| s.trim_start_matches("DISABLED").trim_start_matches([' ', '_'])).collect::<Vec<_>>().join("/"))
        };
        let Some((_, now)) = off.iter().find(|(k, _)| bare(k) == bare(f)) else { continue };
        let (now, want) = (to_text(now), unwrap(&to_text(old)));
        if now.contains("; gachamod:begin") { left += 1; }
        if now == want { same += 1; } else {
            // (the author's own bytes went back: the order, and spaces around a line an older version dropped)
            let sorted = |t: &str| { let mut v: Vec<String> = t.lines().map(|l| l.trim().to_string()).collect(); v.sort(); v };
            assert_eq!(sorted(&now), sorted(&want), "{f}");
            order += 1;
        }
    }
    println!("switching off: {same} inis exactly as without gachamod's lines, {order} with the same lines in another order, {left} still gated");
    assert_eq!(left, 0);

    // on again: what is on stays on, except where two change the same parts
    let before_on = on_now(&db);
    let change = set_all(&db.lock().unwrap(), "zzz", true).unwrap();
    let after_on = on_now(&db);
    let lost: Vec<String> = before_on.difference(&after_on).map(|i| name(&db, i)).collect();
    println!("switching on again: {} on before, {} after, gone {lost:?}, said {:?}", before_on.len(), after_on.len(), change.replaced);
    assert!(after_on.is_subset(&before_on) && lost.iter().all(|n| change.replaced.iter().any(|r| r.name == *n)));
    drop(db);
    let _ = std::fs::remove_dir_all(&root);
}

/// What switching in game off leaves, against the authors' own files: the oldest copy gachamod made of each ini, when it
/// has none of gachamod's lines yet.
#[test]
#[ignore]
fn switching_off_gives_the_authors_files_back() {
    let Some(from) = copy() else { return };
    let root = second(&from, "o");
    let db = open(&root);
    set_all(&db.lock().unwrap(), "zzz", false).unwrap();
    let d = db.lock().unwrap();
    let mut all = crate::backups::list(&d, Some("zzz"), None).unwrap();
    all.reverse();
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    let mut odd: Vec<String> = Vec::new();
    let mut seen = HashSet::new();
    for b in &all {
        for rel in &b.files {
            if !rel.to_lowercase().ends_with(".ini") || !seen.insert((b.mod_id.clone(), rel.clone())) { continue; }
            let mut say = |k: &'static str| *count.entry(k).or_default() += 1;
            let Ok(old) = std::fs::read(crate::backups::folder(&d, &b.id).join(rel)) else { say("copy not readable"); continue };
            let Ok(dir) = crate::library::mod_path(&d, "zzz", &b.mod_id) else { say("mod not in the library any more"); continue };
            let Ok(now) = std::fs::read(dir.join(rel)) else { say("file not in the mod any more"); continue };
            if to_text(&old).contains("; gachamod:") { say("oldest copy already has gachamod's lines"); continue; }
            if old == now { say("byte for byte"); continue; }
            // changes gachamod made on purpose since, or the author's newer version
            let later: Vec<&str> = all.iter().filter(|x| x.mod_id == b.mod_id && x.files.contains(rel) && !x.label.starts_with("Before switching ")).map(|x| x.label.as_str()).collect();
            let sorted = |b: &[u8]| { let mut v: Vec<String> = to_text(b).lines().map(|l| l.trim_end().to_string()).filter(|l| !l.is_empty()).collect(); v.sort(); v };
            if sorted(&old) == sorted(&now) { say("the same lines in another order"); if odd.len() < 6 { odd.push(format!("order: {rel}")); } }
            else if !later.is_empty() { say("changed by a fix or a key since"); }
            else {
                say("different");
                let (a, n) = (to_text(&old), to_text(&now));
                let (x, y): (HashSet<&str>, HashSet<&str>) = (a.lines().map(str::trim).collect(), n.lines().map(str::trim).collect());
                odd.push(format!("different: {rel} ({}): gone {:?}, new {:?}", b.label, x.difference(&y).take(3).collect::<Vec<_>>(), y.difference(&x).take(3).collect::<Vec<_>>()));
            }
        }
    }
    println!("{count:#?}");
    for o in odd.iter().take(25) { println!("{o}"); }
    drop(d);
    drop(db);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
#[ignore]
fn child() {
    let Some(root) = copy() else { return };
    let db = open(&root);
    crate::library::scan(&db, "zzz").unwrap();
}

#[test]
#[ignore]
fn gachamod_closed_in_the_middle_loses_nothing() {
    let Some(from) = copy() else { return };
    let run = |root: &Path, kill: Option<Duration>| {
        let mut c = std::process::Command::new(std::env::current_exe().unwrap()).args(["--ignored", "--exact", "live::real_tests::child"]).env("GACHAMOD_REAL", root)
            .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().unwrap();
        if let Some(after) = kill { std::thread::sleep(after); let _ = c.kill(); }
        c.wait().unwrap().success()
    };
    let work = second(&from, "k");
    let fresh = || { second(&from, "k"); };
    let old = of_mods(&files(&mods_of(&work)));
    let at = Instant::now();
    assert!(run(&work, None));
    let whole = at.elapsed();
    let new = of_mods(&files(&mods_of(&work)));
    println!("whole run {whole:?}, {} files change", differ(&old, &new).len());
    let mut middle = 0;
    for i in 1..=16u32 {
        fresh();
        let done = run(&work, Some(whole * i / 17));
        let now = of_mods(&files(&mods_of(&work)));
        let mut half = 0;
        for (f, bytes) in now.iter().filter(|(f, _)| !f.ends_with(".gachamod-tmp")) {
            assert!(old.get(f) == Some(bytes) || new.get(f) == Some(bytes), "{f} is neither the old nor the new one");
            if old.get(f) != new.get(f) && new.get(f) == Some(bytes) { half += 1; }
        }
        assert!(old.keys().all(|f| now.contains_key(f)), "a file is gone");
        if !done && half > 0 && half < differ(&old, &new).len() { middle += 1; }
        // the next start finishes it
        assert!(run(&work, None));
        assert_eq!(differ(&new, &of_mods(&files(&mods_of(&work))).into_iter().filter(|(f, _)| !f.ends_with(".gachamod-tmp")).collect()), Vec::<&str>::new(), "after being closed at {i}/17");
    }
    println!("closed 16 times, {middle} of them between two files");
    let _ = std::fs::remove_dir_all(&work);
}

/// Every mod as its author wrote it (where gachamod has a copy from before it first switched in game), then live, gated the
/// way the version before did it, through this version's one-time rewrite, and off again: the bytes are the same.
#[test]
#[ignore]
fn a_round_trip_gives_every_byte_back() {
    let Some(from) = copy() else { return };
    let root = second(&from, "r");
    let db = open(&root);
    set_all(&db.lock().unwrap(), "zzz", false).unwrap();
    // the authors' own files back in place
    let mut authors = 0;
    {
        let d = db.lock().unwrap();
        let mut all = crate::backups::list(&d, Some("zzz"), None).unwrap();
        all.reverse();
        let mut seen = HashSet::new();
        for b in &all {
            for rel in b.files.iter().filter(|r| r.to_lowercase().ends_with(".ini")) {
                if !seen.insert((b.mod_id.clone(), rel.clone())) { continue; }
                let (Ok(old), Ok(dir)) = (std::fs::read(crate::backups::folder(&d, &b.id).join(rel)), crate::library::mod_path(&d, "zzz", &b.mod_id)) else { continue };
                if to_text(&old).contains("; gachamod:") || !dir.join(rel).is_file() { continue; }
                std::fs::write(dir.join(rel), &old).unwrap();
                authors += 1;
            }
        }
    }
    crate::library::scan(&db, "zzz").unwrap();
    // by mod, since folders are named on and off
    let inis = |db: &Shared| -> BTreeMap<(String, String), Vec<u8>> {
        crate::library::list(&db.lock().unwrap(), "zzz").unwrap().into_iter().flat_map(|m| {
            crate::ini::mod_inis_off_too(Path::new(&m.path)).into_iter().map(move |(abs, rel)| ((m.id.clone(), rel), std::fs::read(abs).unwrap())).collect::<Vec<_>>()
        }).collect()
    };
    let before = inis(&db);
    set_all(&db.lock().unwrap(), "zzz", true).unwrap();
    // as the version before left them: every section that draws says who is on screen
    let mut old_way = 0;
    {
        let d = db.lock().unwrap();
        let store = load(&d, "zzz");
        for g in &store.groups {
            let mods: Vec<ModEntry> = g.slots.iter().filter_map(|s| crate::library::get(&d, "zzz", &s.mod_id).ok()).collect();
            let raise = group_raises(mods.iter());
            for (s, m) in g.slots.iter().filter_map(|s| mods.iter().find(|m| m.id == s.mod_id).map(|m| (s, m))) {
                let texts: Vec<(PathBuf, String)> = crate::ini::mod_inis(Path::new(&m.path)).into_iter().map(|(abs, _)| { let t = to_text(&std::fs::read(&abs).unwrap()); (abs, t) }).collect();
                let tells = Tells { all: !texts.iter().any(|(_, t)| has_mesh(t)), by: None };
                for (abs, t) in &texts {
                    let Ok(Some(new)) = wrap_gated(t, Gating::of(&store, g, s.slot, m), &raise, &tells, None) else { continue };
                    if new != *t { std::fs::write(abs, to_bytes(&new)).unwrap(); old_way += 1; }
                }
            }
        }
    }
    crate::library::scan(&db, "zzz").unwrap();
    let live = inis(&db);
    let gated = live.iter().filter(|(k, v)| before.get(*k) != Some(*v)).count();
    set_all(&db.lock().unwrap(), "zzz", false).unwrap();
    let after = inis(&db);
    let odd: Vec<&(String, String)> = before.keys().chain(after.keys()).collect::<std::collections::BTreeSet<_>>().into_iter().filter(|k| before.get(*k) != after.get(*k)).collect();
    println!("{} inis, {authors} of them the authors' own, {gated} changed while live, {old_way} of them gated the old way first; {} not the same after switching off", before.len(), odd.len());
    for (id, rel) in odd.iter().take(12) {
        let (a, b) = (before.get(&(id.clone(), rel.clone())).map(|b| to_text(b)).unwrap_or_default(), after.get(&(id.clone(), rel.clone())).map(|b| to_text(b)).unwrap_or_default());
        println!("  {rel}: {} and {} bytes, first at line {:?}", a.len(), b.len(), a.lines().zip(b.lines()).position(|(x, y)| x != y));
    }
    assert!(odd.is_empty() && authors > 100 && gated > 100 && old_way > 50);
    drop(db);
    let _ = std::fs::remove_dir_all(&root);
}

/// The owner's profiles, switched around 20 times with a game that loses keys, saves late, and is closed and started in
/// between: every row of every profile is the same before and after.
#[test]
#[ignore]
fn real_profiles_survive_twenty_switches() {
    let Some(from) = copy() else { return };
    let root = second(&from, "p");
    let db = open(&root);
    crate::library::scan(&db, "zzz").unwrap();
    let ids: Vec<i64> = crate::profiles::list(&db.lock().unwrap(), "zzz").unwrap().iter().map(|p| p.id).collect();
    let rows = || -> Vec<(i64, String, bool)> {
        let d = db.lock().unwrap();
        let mut st = d.conn.prepare("SELECT profile_id, mod_id, enabled FROM profile_mods ORDER BY 1, 2").unwrap();
        let v = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, i64>(2)? != 0))).unwrap().collect::<std::result::Result<Vec<_>, _>>().unwrap();
        v
    };
    let imp = crate::games::importer_dir(&db.lock().unwrap(), "zzz").unwrap();
    // every mod has its row in every profile from the first round on
    for id in ids.iter().chain(&ids[..1]) { crate::profiles::activate(&db.lock().unwrap(), *id).unwrap(); }
    let before = rows();
    // (a profile also remembers mods that aren't there any more)
    let there: HashSet<String> = crate::library::list(&db.lock().unwrap(), "zzz").unwrap().into_iter().map(|m| m.id).collect();
    let on_of = |id: i64| before.iter().filter(|r| r.0 == id && r.2 && there.contains(&r.1)).map(|r| r.1.clone()).collect::<std::collections::BTreeSet<_>>();
    let mut game: BTreeMap<u32, u32> = load(&db.lock().unwrap(), "zzz").groups.iter().map(|g| (g.n, g.active)).collect();
    let mut r = 0x1234_5678_9abc_def1u64;
    let mut dice = move |n: u64| { r ^= r << 13; r ^= r >> 7; r ^= r << 17; r % n };
    crate::launch::TEST_RUNNING.with(|x| x.set(true));
    TEST_TAPS.with(|t| t.set(true));
    note_loaded(&db.lock().unwrap(), "zzz");
    let save = |game: &BTreeMap<u32, u32>, asked: u32| {
        std::thread::sleep(std::time::Duration::from_millis(5));
        let mut text = std::fs::read_to_string(imp.join("d3dx_user.ini")).unwrap_or_else(|_| "[Constants]\n".into());
        text = text.lines().filter(|l| !l.starts_with("$\\gachamod\\live\\g") && !l.starts_with("$\\gachamod\\live\\asked")).map(|l| format!("{l}\n")).collect();
        for (g, s) in game { text.push_str(&format!("$\\gachamod\\live\\g{g} = {s}\n")); }
        text.push_str(&format!("$\\gachamod\\live\\asked = {asked}\n"));
        std::fs::write(imp.join("d3dx_user.ini"), text).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    let (mut sent_all, mut lost_all) = (0, 0);
    for step in 0..20 {
        let id = ids[dice(ids.len() as u64) as usize];
        // the game saves something else in the middle of it, with what it had
        if dice(2) == 0 { save(&game, 0); follow_game(&db.lock().unwrap(), "zzz"); }
        crate::profiles::activate(&db.lock().unwrap(), id).unwrap();
        if dice(2) == 0 { save(&game, 0); follow_game(&db.lock().unwrap(), "zzz"); }
        let lost = dice(3);
        if dice(4) != 0 {
            let keys = sends(|q| q.iter().map(|e| (e.1, e.2)).collect::<Vec<_>>());
            flush_sends(&db);
            for (g, s) in keys.into_iter().filter(|k| k.0 <= MAX_GROUPS) { if dice(3) >= lost { game.insert(g, s); sent_all += 1; } else { lost_all += 1; } }
        }
        save(&game, 0);
        follow_game(&db.lock().unwrap(), "zzz");
        if dice(5) == 0 {
            crate::launch::TEST_RUNNING.with(|x| x.set(false));
            crate::library::game_closed(&db.lock().unwrap(), "zzz");
            crate::library::scan(&db, "zzz").unwrap();
            for (k, v) in crate::ini::user_values(&imp, "gachamod\\live\\") { if let (Some(g), Ok(v)) = (k.strip_prefix('g').and_then(|n| n.parse().ok()), v.parse::<f64>()) { game.insert(g, v as u32); } }
            crate::launch::TEST_RUNNING.with(|x| x.set(true));
            note_loaded(&db.lock().unwrap(), "zzz");
        }
        assert_eq!(rows(), before, "after switch {step}, to profile {id}");
        let stays: std::collections::BTreeSet<String> = crate::profiles::stays_on(&db, id).unwrap().into_iter().map(|s| s.mod_id).collect();
        let on: std::collections::BTreeSet<String> = crate::library::list(&db.lock().unwrap(), "zzz").unwrap().into_iter().filter(|m| m.enabled && !stays.contains(&m.id)).map(|m| m.id).collect();
        assert_eq!(on, on_of(id).into_iter().filter(|i| !stays.contains(i)).collect(), "what is on after switch {step}, to profile {id}");
    }
    println!("20 switches between {} profiles, {} rows the same; {sent_all} keys heard, {lost_all} lost", ids.len(), before.len());
    for id in ids.iter().chain(&ids) {
        let at = Instant::now();
        crate::profiles::activate(&db.lock().unwrap(), *id).unwrap();
        let took = at.elapsed().as_millis();
        let n = sends(|q| q.len());
        let flushed = crate::progress::counted(|| flush_sends(&db)).1.max(1);
        println!("to profile {id}: activate {took} ms, {n} picks in {flushed} messages");
    }
    crate::launch::TEST_RUNNING.with(|x| x.set(false));
    TEST_TAPS.with(|t| t.set(false));
    drop(db);
    let _ = std::fs::remove_dir_all(&root);
}

/// A second scan of the owner's library, and the part of it that looks at bodies.
#[test]
#[ignore]
fn how_long_a_scan_takes() {
    let Some(from) = copy() else { return };
    let root = second(&from, "t");
    let db = open(&root);
    crate::library::scan(&db, "zzz").unwrap();
    let ms = |f: &mut dyn FnMut()| { let at = Instant::now(); f(); at.elapsed().as_millis() };
    let scans: Vec<u128> = (0..5).map(|_| ms(&mut || { crate::library::scan(&db, "zzz").unwrap(); })).collect();
    let bodies: Vec<u128> = (0..5).map(|_| ms(&mut || { regroup(&db.lock().unwrap(), "zzz"); })).collect();
    let gates: Vec<u128> = (0..5).map(|_| ms(&mut || { regate(&db.lock().unwrap(), "zzz"); })).collect();
    println!("scan {scans:?} ms, of it bodies {bodies:?} ms, gates {gates:?} ms, {} mods", crate::library::list(&db.lock().unwrap(), "zzz").unwrap().len());
    drop(db);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
#[ignore]
fn where_a_switch_spends_its_time() {
    let Some(from) = copy() else { return };
    let root = second(&from, "w");
    let db = open(&root);
    crate::library::scan(&db, "zzz").unwrap();
    let ids: Vec<i64> = crate::profiles::list(&db.lock().unwrap(), "zzz").unwrap().iter().map(|p| p.id).collect();
    crate::launch::TEST_RUNNING.with(|x| x.set(true));
    TEST_TAPS.with(|t| t.set(true));
    note_loaded(&db.lock().unwrap(), "zzz");
    for id in &ids { let at = Instant::now(); crate::profiles::activate(&db.lock().unwrap(), *id).unwrap(); println!("activate {} ms", at.elapsed().as_millis()); flush_sends(&db); }
    let d = db.lock().unwrap();
    let ms = |what: &str, f: &mut dyn FnMut()| { let t: Vec<u128> = (0..3).map(|_| { let at = Instant::now(); f(); at.elapsed().as_millis() }).collect(); println!("{what}: {t:?} ms"); };
    let store = load(&d, "zzz");
    ms("list", &mut || { crate::library::list(&d, "zzz").unwrap(); });
    ms("load_synced", &mut || { load_synced(&d, "zzz"); });
    ms("write_live_ini", &mut || { write_live_ini(&d, "zzz", &store).unwrap(); });
    ms("options", &mut || { d.set_setting("x.timing", &crate::library::new_id()).unwrap(); options::missing(&d, "zzz", ids[1], Some(ids[0])); });
    ms("options again", &mut || { options::missing(&d, "zzz", ids[1], Some(ids[0])); });
    let imp = crate::games::importer_dir(&d, "zzz").unwrap();
    ms("d3dx_user.ini", &mut || { crate::ini::user_values(&imp, ""); });
    ms("values of one profile", &mut || { crate::profiles::options(&d, ids[0]); });
    ms("key_sheets", &mut || { key_sheets(&d, "zzz", &store); });
    ms("menu_sync", &mut || { menu_sync(&d, "zzz"); });
    let mods = crate::library::list(&d, "zzz").unwrap();
    ms("quick facts", &mut || { for m in &mods { crate::ini::quick_facts(Path::new(&m.path)); } });
    ms("stays_for", &mut || { for m in mods.iter().take(5) { stays_for(&d, "zzz", m, |_| false); } });
    drop(d);
    drop(db);
    let _ = std::fs::remove_dir_all(&root);
}
