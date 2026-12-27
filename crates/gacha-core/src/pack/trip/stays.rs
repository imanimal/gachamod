//! What a player set on their mods stays, whatever happens to a mod: an update, its Undo, a removal and back, another
//! character, a profile switch. PC A of the library trip has nearly every setting already; `dressed` adds the rest.

use super::*;
use crate::install::InstallOutcome;
use crate::launch;

/// Everything a player can set, on a PC that switches skins in game (`live`) or doesn't, and the pages of its mods with a
/// newer file each (the old number + 1000): other textures and another picture by the author, the same keys.
fn dressed(live: bool) -> (Pc, Shelf) {
    let (a, mut shelf) = make_pc_a();
    shelf.insert(113, Page { mod_id: 13, name: "twin.zip".into(), files: plain("", "aa000001") });
    get(&a, &shelf, "zzz", 113, "Twin", "Ellen Joe", &[], false);
    for (file, page) in shelf.clone().into_iter().filter(|(f, _)| *f < 200) {
        let files = page.files.into_iter().map(|(rel, mut bytes)| { if !rel.ends_with(".ini") { bytes.extend(b"new"); } (rel, bytes) }).collect();
        shelf.insert(file + 1000, Page { files, ..page });
    }
    if !live { crate::live::set_all(&a.db(), "zzz", false).unwrap(); }
    for m in ["Coca Cola", "Cola Hair", "Bunny", "Bunny Ears", "Red version", "Quiet Keys"] { a.on("zzz", m, true); }
    // Keep both: another skin of the character on next to the one in use, and the clash between the two ignored
    a.on("zzz", "Twin", true);
    let id = |m: &str| a.named("zzz", m).id;
    let (cola, twin, hair, quiet) = (id("Coca Cola"), id("Twin"), id("Cola Hair"), id("Quiet Keys"));
    ini::ignore_conflict(&a.db(), "zzz", &[cola, twin], true).unwrap();
    if live { crate::live::remove(&a.db(), "zzz", &[quiet]).unwrap(); }
    a.meta("zzz", "Coca Cola", MetaPatch { outfit: Some("default".into()), ..Default::default() });
    a.meta("zzz", "Cola Hair", MetaPatch { outfit: Some("default".into()), notes: Some("goes with the coat".into()), ..Default::default() });
    a.meta("zzz", "Red version", MetaPatch { character: Some("Zhu Yuan".into()), ..Default::default() });
    library::set_preview(&a.db(), "zzz", &hair, b"\x89PNG hair of mine", "png").unwrap();
    pick(&a, "zzz", "Cola Hair", "hat", "1");
    pick(&a, "zzz", "Season Pack", "coat", "1");
    library::scan(&a.db, "zzz").unwrap();
    (a, shelf)
}

/// `facts`, with who shows in the game and which clashes are ignored. Files count only when `files`.
fn all(pc: &Pc, files: bool) -> Facts {
    let mut out = facts(pc, "zzz");
    for f in out.values_mut() { f.retain(|k, _| files || !k.starts_with("file ") && !["version", "source"].contains(&k.as_str())); }
    let db = pc.db();
    let names: HashMap<String, String> = library::list(&db, "zzz").unwrap().into_iter().map(|m| (m.id, m.name)).collect();
    for g in crate::live::info(&db, "zzz").unwrap().groups {
        let mut mods: Vec<&str> = g.mods.iter().map(|m| m.name.as_str()).collect();
        mods.sort();
        let shows = g.mods.iter().find(|m| m.slot == g.active).map(|m| m.name.clone()).unwrap_or_default();
        out.insert(format!("in game {}", mods.join(", ")), BTreeMap::from([("shows".to_string(), shows)]));
    }
    let mut pairs: Vec<String> = ini::ignored_pairs(&db, "zzz").iter().map(|p| { let mut v: Vec<&str> = p.split('+').map(|i| names.get(i).map_or("?", String::as_str)).collect(); v.sort(); v.join(" and ") }).collect();
    pairs.sort();
    out.insert("ignored clashes".into(), BTreeMap::from([("of".to_string(), pairs.join(", "))]));
    out
}

const FROM_PAGES: [(&str, u64); 11] = [("Coca Cola", 101), ("Cola Hair", 102), ("Bunny", 103), ("Bunny Ears", 104), ("Season Pack", 105), ("Looks", 106),
    ("Red version", 109), ("Blue version", 110), ("Suit", 111), ("Quiet Keys", 112), ("Twin", 113)];

/// The file as the queue installs it: named and filed as its page says.
fn arrive(pc: &Pc, shelf: &Shelf, file: u64, replaces: Option<String>) -> InstallOutcome {
    let stage = pc.data().join("staging").join(library::new_id());
    unpack(shelf, file, &stage);
    let meta = InstallMeta { name: Some(format!("Page {file}")), character: Some("Ellen Joe".into()), source: Some(source(shelf, file)), version: Some("1.3".into()), replaces, ..Default::default() };
    let o = place(&pc.db, &pc.data(), "zzz", &stage, &meta, &[]).unwrap();
    match &o.needs_choice {
        // of the page with two looks the player takes the same one again
        Some(c) => { let picks: Vec<String> = c.iter().map(|c| c.key.clone()).filter(|k| k != "Looks/A").collect(); place(&pc.db, &pc.data(), "zzz", &stage, &meta, &picks).unwrap() }
        None => o,
    }
}

fn updated(live: bool, running: bool) {
    let (a, shelf) = dressed(live);
    launch::TEST_RUNNING.with(|r| r.set(running));
    let before = all(&a, false);
    let mut lost = Vec::new();
    for (name, file) in FROM_PAGES {
        let had = all(&a, false);
        let o = arrive(&a, &shelf, file + 1000, Some(a.named("zzz", name).id));
        assert_eq!(o.installed.len(), 1, "{name}: {:?}", o.notes);
        lost.extend(differences(&had, &all(&a, false), None).into_iter().map(|d| format!("update of {name}: {d}")));
    }
    library::scan(&a.db, "zzz").unwrap();
    lost.extend(differences(&before, &all(&a, false), None).into_iter().map(|d| format!("after all: {d}")));
    assert!(lost.is_empty(), "live {live}, running {running}: {lost:#?}");
}
#[test]
fn an_update_keeps_what_the_player_set() { in_time(|| updated(false, false)) }
#[test]
fn an_update_keeps_what_the_player_set_in_game() { in_time(|| updated(true, false)) }
#[test]
fn an_update_keeps_what_the_player_set_while_playing() { in_time(|| updated(true, true)) }

/// The author calls the ini something else in the new version: the options and keys of the player follow it, in every profile.
#[test]
fn a_new_name_for_the_ini_loses_nothing() { for running in [false, true] { in_time(move || {
    let (a, mut shelf) = dressed(true);
    launch::TEST_RUNNING.with(|r| r.set(running));
    for f in [1101, 1111] { shelf.get_mut(&f).unwrap().files[0].0 = "Coat v2.ini".into(); }
    pick(&a, "zzz", "Suit", "hat", "1");
    let facts = |a: &Pc| {
        let mut f = all(a, false);
        for (k, v) in f.values_mut().flatten() {
            *v = v.replace("coat v2.ini", "mod.ini").replace("Coat v2.ini", "mod.ini");
            // the old ini's lines are in the loader's file until the game saves the next time
            if k == "options" { let mut o: Vec<&str> = v.split(", ").collect(); o.dedup(); *v = o.join(", "); }
        }
        f
    };
    let before = facts(&a);
    for (name, file) in [("Coca Cola", 1101), ("Suit", 1111)] { arrive(&a, &shelf, file, Some(a.named("zzz", name).id)); }
    let lost = differences(&before, &facts(&a), None);
    assert!(lost.is_empty(), "running {running}: {lost:#?}");
}) } }

/// An update that is only a new ini goes into the mod: that ini comes without the keys the player picked.
#[test]
fn a_new_ini_alone_keeps_the_players_keys() { for live in [false, true] { in_time(move || {
    let (a, mut shelf) = dressed(live);
    let before = all(&a, false);
    let whole = all(&a, true);
    let mut lost = Vec::new();
    for (name, file) in [("Coca Cola", 101), ("Quiet Keys", 112)] {
        let old = &shelf[&file];
        let mut new = old.files[0].1.clone();
        new.extend(b"; for the new version of the game\r\n");
        let page = Page { mod_id: old.mod_id, name: "fix.zip".into(), files: vec![("mod.ini".into(), new)] };
        shelf.insert(file + 2000, page);
        let o = arrive(&a, &shelf, file + 2000, Some(a.named("zzz", name).id));
        assert!(o.installed.is_empty() && o.replaced_in.is_some(), "{:?}", o.notes);
        lost.extend(differences(&before, &all(&a, false), None).into_iter().map(|d| format!("ini for {name}: {d}")));
        crate::backups::restore(&a.db(), &o.undo.unwrap()).unwrap();
        library::scan(&a.db, "zzz").unwrap();
        lost.extend(differences(&whole, &all(&a, true), None).into_iter().filter(|d| !d.contains(": source: ")).map(|d| format!("ini for {name} undone: {d}")));
    }
    assert!(lost.is_empty(), "live {live}: {lost:#?}");
}) } }

fn updated_and_back(live: bool, running: bool) {
    let (a, shelf) = dressed(live);
    launch::TEST_RUNNING.with(|r| r.set(running));
    a.db().set_setting("trash.days", "0").unwrap();
    let before = all(&a, true);
    let mut lost = Vec::new();
    for (name, file) in FROM_PAGES {
        arrive(&a, &shelf, file + 1000, Some(a.named("zzz", name).id));
        let old = library::trash_list(&a.db(), "zzz").unwrap().remove(0);
        assert_eq!((old.name.as_str(), old.reason.as_str()), (name, "replaced"));
        library::trash_restore(&a.db(), old.id).unwrap();
        lost.extend(differences(&before, &all(&a, true), None).into_iter().map(|d| format!("{name} put back: {d}")));
    }
    assert!(lost.is_empty(), "live {live}, running {running}: {lost:#?}");
}
#[test]
fn undo_of_an_update_brings_the_old_copy_back_as_it_was() { in_time(|| updated_and_back(false, false)) }
#[test]
fn undo_of_an_update_brings_the_old_copy_back_as_it_was_in_game() { in_time(|| updated_and_back(true, false)) }
#[test]
fn undo_of_an_update_brings_the_old_copy_back_as_it_was_while_playing() { in_time(|| updated_and_back(true, true)) }

/// The update can be put back in after its Undo, as the page of removed mods does it.
#[test]
fn an_update_undone_and_redone_keeps_what_the_player_set() { in_time(|| {
    let (a, shelf) = dressed(true);
    let before = all(&a, false);
    arrive(&a, &shelf, 1101, Some(a.named("zzz", "Coca Cola").id));
    let updated = all(&a, true);
    for _ in 0..2 {
        let old = library::trash_list(&a.db(), "zzz").unwrap().remove(0);
        library::trash_restore(&a.db(), old.id).unwrap();
        assert_eq!(library::trash_list(&a.db(), "zzz").unwrap().len(), 1);
    }
    assert_eq!(differences(&updated, &all(&a, true), None), Vec::<String>::new());
    assert_eq!(differences(&before, &all(&a, false), None), Vec::<String>::new());
}) }

/// A file of one of the two copies is open in another program: nothing changes, not for the game either.
#[cfg(windows)]
#[test]
fn a_copy_that_cant_move_stays_as_it_was() { for running in [false, true] { in_time(move || {
    use std::os::windows::fs::OpenOptionsExt;
    let (a, shelf) = dressed(true);
    launch::TEST_RUNNING.with(|r| r.set(running));
    arrive(&a, &shelf, 1101, Some(a.named("zzz", "Coca Cola").id));
    let before = all(&a, true);
    let new = a.named("zzz", "Coca Cola");
    let old = library::trash_list(&a.db(), "zzz").unwrap().remove(0).id;
    let kept: String = a.db().conn.query_row("SELECT kept_path FROM trash WHERE id = ?1", [old], |r| r.get(0)).unwrap();
    for dir in [&kept, &new.path] {
        let held = fs::OpenOptions::new().read(true).share_mode(1).open(Path::new(dir).join("mod.ini")).unwrap();
        library::trash_restore(&a.db(), old).unwrap_err();
        if *dir == new.path { library::remove(&a.db(), &a.data(), "zzz", &[new.id.clone()], "removed").unwrap_err(); }
        drop(held);
        library::scan(&a.db, "zzz").unwrap();
        assert_eq!(differences(&before, &all(&a, true), None), Vec::<String>::new(), "running {running}, open in {dir}");
        assert_eq!(library::trash_list(&a.db(), "zzz").unwrap().len(), 1);
    }
    library::trash_restore(&a.db(), old).unwrap();
}) } }

/// What the player set on the new copy goes along to the old one.
#[test]
fn what_was_set_after_an_update_stays_when_it_is_undone() { for live in [false, true] { in_time(move || {
    let (a, shelf) = dressed(live);
    for (name, file) in [("Coca Cola", 1101), ("Season Pack", 1105)] { arrive(&a, &shelf, file, Some(a.named("zzz", name).id)); }
    a.meta("zzz", "Coca Cola", MetaPatch { tags: Some(vec!["later".into()]), notes: Some("written later".into()), favorite: Some(false), ..Default::default() });
    let (cola, season) = (a.named("zzz", "Coca Cola"), a.named("zzz", "Season Pack"));
    library::set_preview(&a.db(), "zzz", &cola.id, b"\x89PNG a later picture", "png").unwrap();
    let ini = ini::mod_inis(Path::new(&cola.path)).into_iter().next().unwrap().1;
    crate::keys::rebind(&a.db(), "zzz", &cola.id, &crate::keys::KeyTarget { ini, section: "KeyHat".into(), field: "key".into(), index: 0 }, "VK_F7").unwrap();
    pick(&a, "zzz", "Coca Cola", "hat", "1");
    let hat = library::parts(&a.db(), "zzz", &season.id).unwrap().into_iter().find(|p| p.name == "Hat").unwrap();
    library::set_part(&a.db(), "zzz", &season.id, &hat.folder, true).unwrap();
    library::scan(&a.db, "zzz").unwrap();
    let had = all(&a, false);
    let old = library::trash_list(&a.db(), "zzz").unwrap();
    assert_eq!(old.len(), 2);
    for o in old { library::trash_restore(&a.db(), o.id).unwrap(); }
    library::scan(&a.db, "zzz").unwrap();
    let lost = differences(&had, &all(&a, false), None);
    assert!(lost.is_empty(), "live {live}: {lost:#?}");
}) } }

/// The ten minutes Undo has are over, and the files of removed mods go.
fn files_go(a: &Pc) {
    a.db().conn.execute("UPDATE trash SET removed_at = removed_at - 1000", []).unwrap();
    library::purge_expired(&a.db()).unwrap();
}

fn removed_and_back(live: bool, how: &str) {
    let (a, shelf) = dressed(live);
    a.db().set_setting("trash.days", if how == "archive" { "0" } else { "14" }).unwrap();
    let before = all(&a, how == "put back");
    let mut lost: Vec<String> = Vec::new();
    for (name, file) in FROM_PAGES {
        let id = a.named("zzz", name).id;
        let was = library::remove(&a.db(), &a.data(), "zzz", &[id], "removed").unwrap().states.was;
        if how == "put back" {
            let gone = library::trash_list(&a.db(), "zzz").unwrap().remove(0);
            library::trash_restore(&a.db(), gone.id).unwrap();
        } else {
            if how == "archive" { files_go(&a); }
            arrive(&a, &shelf, file + 1000, None);
        }
        // what Undo does next, and a new copy comes back off
        library::put_back(&a.db, "zzz", &was).unwrap();
        lost.extend(differences(&before, &all(&a, how == "put back"), None).into_iter().map(|d| format!("{name}, {how}: {d}")));
    }
    // a new download has a folder of its own
    lost.retain(|d| how == "put back" || !d.contains(": folder: "));
    assert!(lost.is_empty(), "live {live}: {lost:#?}");
}
#[test]
fn a_mod_put_back_from_the_trash_is_as_it_was() { for live in [false, true] { in_time(move || removed_and_back(live, "put back")) } }
#[test]
fn a_mod_installed_again_from_the_trash_is_as_it_was() { in_time(|| removed_and_back(false, "trash")) }
#[test]
fn a_mod_installed_again_after_its_files_went_is_as_it_was() { for live in [false, true] { in_time(move || removed_and_back(live, "archive")) } }

/// A mod removed with an older gachamod, which wrote down less: what it did write comes back.
#[test]
fn an_older_record_gives_what_it_has() { in_time(|| {
    let (a, shelf) = dressed(false);
    a.db().set_setting("trash.days", "0").unwrap();
    let before = all(&a, false);
    let id = a.named("zzz", "Cola Hair").id;
    library::remove(&a.db(), &a.data(), "zzz", &[id], "removed").unwrap();
    files_go(&a);
    assert_eq!(a.db().conn.execute("UPDATE archive SET data = json_remove(data, '$.own') WHERE json_extract(data, '$.own') IS NOT NULL", []).unwrap(), 1);
    arrive(&a, &shelf, 1102, None);
    let after = all(&a, false);
    for k in ["sub-mod of", "outfit", "notes", "tags", "favourite", "options", "own picture", "character"] { assert_eq!(after["Cola Hair"][k], before["Cola Hair"][k], "{k}"); }
}) }

/// Another character and back, and another profile and back.
#[test]
fn moves_and_profiles_keep_what_the_player_set() { for live in [false, true] { in_time(move || {
    let (a, _) = dressed(live);
    let before = all(&a, true);
    let mut lost = Vec::new();
    for (name, _) in FROM_PAGES {
        let was = a.named("zzz", name).character.unwrap_or_default();
        a.meta("zzz", name, MetaPatch { character: Some("Anby Demara".into()), ..Default::default() });
        library::scan(&a.db, "zzz").unwrap();
        let there = [format!("{name}: character: "), format!("{name}: outfit: ")];
        lost.extend(differences(&before, &all(&a, true), None).into_iter().filter(|d| !there.iter().any(|t| d.starts_with(t))).map(|d| format!("{name} moved: {d}")));
        a.meta("zzz", name, MetaPatch { character: Some(was), ..Default::default() });
        library::scan(&a.db, "zzz").unwrap();
        lost.extend(differences(&before, &all(&a, true), None).into_iter().map(|d| format!("{name} moved back: {d}")));
    }
    let list = profiles::list(&a.db(), "zzz").unwrap();
    let mine = list.iter().find(|p| p.active).unwrap().id;
    for p in list.iter().filter(|p| !p.active) {
        profiles::activate(&a.db(), p.id).unwrap();
        profiles::activate(&a.db(), mine).unwrap();
        // a profile takes on the options of mods it says nothing about, and loses none
        lost.extend(differences(&before, &all(&a, true), None).into_iter().filter(|d| !(d.starts_with("profile ") && d.contains(": options: "))).map(|d| format!("{} and back: {d}", p.name)));
    }
    assert!(lost.is_empty(), "live {live}: {lost:#?}");
}) } }
