//! Undo and Redo of everything that turns mods on or off. `noted` runs a change and keeps how each mod it touched was
//! before and after (`ModChange::states`); `put_back` makes them that way again. Every mod goes back to exactly what it
//! was, in-game switching and waiting option values included, and no other mod changes: the character's other skins
//! stay as they are.

use super::*;
use crate::model::{ModState, ModStates, StateChange};

/// How mods are at one moment, by id, to tell later what a change did to them. `live` is always filled here.
pub(super) struct Look { mods: HashMap<String, ModState>, live_all: bool }

impl Look {
    /// `rows`: the mods as they are now.
    pub fn at(db: &Db, game: &str, rows: &[ModEntry]) -> Self {
        let places = crate::live::places(db, game);
        let mods = rows.iter().map(|m| (m.id.clone(), ModState {
            id: m.id.clone(), name: m.name.clone(), on: m.enabled, standby: m.standby, live: Some(places.get(&m.id).copied().unwrap_or_default()),
            // only a sub-mod can have the mark, so the others' details aren't read
            off_with_parent: m.parent.is_some() && off_with_parent(m),
        })).collect();
        Look { mods, live_all: crate::live::all_on(db, game) }
    }

    /// What was done to these mods since `before`. With `all` of them looked at, one that isn't there was removed: it is
    /// in `was` only, with its place in in-game switching for when it comes back.
    pub fn since(mut self, before: Look, all: bool) -> StateChange {
        let mut states = StateChange::default();
        if before.live_all != self.live_all { (states.was.live_all, states.now.live_all) = (Some(before.live_all), Some(self.live_all)); }
        for (id, mut was) in before.mods {
            match self.mods.remove(&id) {
                Some(mut now) => {
                    if now.live == was.live { (now.live, was.live) = (None, None); }
                    if now == was { continue; }
                    states.now.mods.push(now);
                }
                None if all => was.live = was.live.filter(|p| p.1 > 0),
                None => continue,
            }
            states.was.mods.push(was);
        }
        for l in [&mut states.was.mods, &mut states.now.mods] { l.sort_by(|a, b| a.id.cmp(&b.id)); }
        states
    }
}

/// Run a change and note what it did to the mods.
pub(crate) fn noted<T>(db: &Db, game: &str, change: impl FnOnce() -> Result<T>) -> Result<(T, StateChange)> {
    let before = Look::at(db, game, &list(db, game)?);
    let out = change()?;
    Ok((out, Look::at(db, game, &list(db, game)?).since(before, true)))
}

/// Make these mods what `states` says they were. One whose folder is gone since is named once in a note, and the rest
/// still go back; an error (`Error::Gone`) when none of them is there.
pub fn put_back(db: &Shared, game: &str, states: &ModStates) -> Result<ModChange> {
    // renamed, moved or put back in Explorer: a scan finds it by the id in it
    let lost = {
        let d = lock(db)?;
        states.mods.iter().any(|s| !get(&d, game, &s.id).is_ok_and(|m| Path::new(&m.path).is_dir()))
    };
    if lost { crate::progress::aside(0.0, 0.3, || scan(db, game))?; }
    put(&*lock(db)?, game, states)
}

/// `put_back` with the database held.
pub(crate) fn put(db: &Db, game: &str, states: &ModStates) -> Result<ModChange> {
    let _hold = crate::watch::hold(game);
    let before = list(db, game)?;
    let row = |id: &str| before.iter().find(|m| m.id == id);
    let (mods, gone): (Vec<&ModState>, Vec<&ModState>) = states.mods.iter().partition(|s| row(&s.id).is_some_and(|m| Path::new(&m.path).is_dir()));
    let names: Vec<String> = gone.iter().map(|s| s.name.clone()).collect();
    let missing = match names.as_slice() {
        [] => None,
        [one] => Some(format!("{one} isn't in the Mods folder any more")),
        _ => Some(format!("{} aren't in the Mods folder any more", ini::oxford(&names, 4))),
    };
    if let (true, Some(text)) = (mods.is_empty(), &missing) { return Err(Error::Gone(text.clone())); }
    if let Some(on) = states.live_all { db.set_setting(&format!("{game}.liveAll"), if on { "1" } else { "0" })?; }

    // in or out of in-game switching first: a mod in it is picked there, one that isn't has its folder renamed
    let mut change = ModChange::default();
    let places = crate::live::places(db, game);
    let out: Vec<String> = mods.iter().filter(|s| s.live == Some((0, 0)) && places.contains_key(&s.id)).map(|s| s.id.clone()).collect();
    let back: HashMap<String, (u32, u32)> = mods.iter().filter(|s| !places.contains_key(&s.id)).filter_map(|s| Some((s.id.clone(), s.live.filter(|p| p.1 > 0)?))).collect();
    // one whose files can't be written stays as it is there, is said, and still goes on or off
    if !out.is_empty() { if let Err(e) = crate::progress::part(0.3, 0.5, || crate::live::take_out(db, game, &out)) { change.notes.push(e.to_string()); } }
    if !back.is_empty() {
        let c = crate::progress::part(0.3, 0.5, || crate::live::put_in(db, game, &back))?;
        change.notes.extend(c.skipped.iter().map(|s| format!("{} can't be switched in game: {}", s.name, s.reason)));
    }

    // off before on, so a character's pick ends on the skin that showed
    let targets: Vec<(String, bool)> = [false, true].into_iter().flat_map(|on| mods.iter().filter(move |s| s.on == on).map(|s| (s.id.clone(), s.on))).collect();
    let c = crate::progress::part(0.5, 0.9, || route(db, game, &targets, false))?;
    change.changed.extend(c.changed);
    change.notes.extend(c.notes);
    let live = crate::live::places(db, game);
    let folders: Vec<(String, bool)> = mods.iter().filter(|s| !s.on && live.contains_key(&s.id) && get(db, game, &s.id).is_ok_and(|m| m.loaded() != s.standby)).map(|s| (s.id.clone(), s.standby)).collect();
    if !folders.is_empty() { crate::live::load_folders(db, game, &folders)?; }
    for s in mods.iter().filter(|s| s.off_with_parent || row(&s.id).is_some_and(|m| m.parent.is_some())) { let _ = set_off_with_parent(db, game, &s.id, s.off_with_parent); }

    // the rows as they are now, the ones only in-game switching moved too
    change.changed = mods.iter().filter_map(|s| get(db, game, &s.id).ok())
        .filter(|m| row(&m.id) != Some(m) || out.contains(&m.id) || back.contains_key(&m.id)).collect();
    crate::progress::aside(0.9, 1.0, || recount_into(db, game, &mut change, Some(&before)));
    finish_toggles(db, game, &change);
    change.notes.extend(missing);
    Ok(change)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{by_name, Tree};
    use super::*;

    /// A mod that draws, so it can switch in game, with a value the game saves.
    const DRAWS: &str = "[Constants]\nglobal persist $swapvar = 0\n[TextureOverrideBody]\nhash = 0011aabb\nib = ResourceIB\ndrawindexed = auto\n";

    /// How the library looks to the player and to the game: each mod with its state, its slot, its options and its inis.
    fn picture(db: &Shared) -> Vec<String> {
        let d = db.lock().unwrap();
        let places = crate::live::places(&d, "zzz");
        let mut out: Vec<String> = list(&d, "zzz").unwrap().into_iter().map(|m| {
            let vars: Vec<String> = saved_vars(&d, "zzz", &m.id).unwrap().into_iter().map(|v| format!("{}={}", v.var, v.value)).collect();
            format!("{} on={} standby={} live={:?} with_parent={} vars={vars:?}\n{}", m.name, m.enabled, m.standby, places.get(&m.id), off_with_parent(&m),
                fs::read_to_string(Path::new(&m.path).join("mod.ini")).unwrap_or_default())
        }).collect();
        out.sort();
        out.push(format!("every character: {}, {:?}", crate::live::all_on(&d, "zzz"), crate::live::info(&d, "zzz").unwrap().groups.iter().map(|g| (g.group, g.active)).collect::<Vec<_>>()));
        out
    }

    struct Case { t: Tree, db: Shared }
    impl Case {
        fn new(tag: &str, mods: &[&str]) -> Self {
            let t = Tree::new(tag);
            for rel in mods { fs::write(t.add(rel).join("mod.ini"), DRAWS).unwrap(); }
            let db = t.db();
            scan(&db, "zzz").unwrap();
            Case { t, db }
        }
        fn id(&self, name: &str) -> String { by_name(&list(&self.db.lock().unwrap(), "zzz").unwrap(), name).id.clone() }
        fn ids(&self, names: &[&str]) -> Vec<String> { names.iter().map(|n| self.id(n)).collect() }
        /// Do it, undo it, redo it and undo it again: each time everything is as it was then.
        fn there_and_back(&self, what: &str, act: impl FnOnce(&Db) -> StateChange) {
            let before = picture(&self.db);
            let s = act(&self.db.lock().unwrap());
            let after = picture(&self.db);
            assert_ne!(before, after, "{what}: nothing happened");
            for round in ["first", "second"] {
                put_back(&self.db, "zzz", &s.was).unwrap();
                assert_eq!(picture(&self.db), before, "{what}: {round} Undo");
                put_back(&self.db, "zzz", &s.now).unwrap();
                assert_eq!(picture(&self.db), after, "{what}: {round} Redo");
            }
            put_back(&self.db, "zzz", &s.was).unwrap();
        }
        fn switch(&self, what: &str, names: &[&str], on: bool, others: Option<bool>) {
            let ids = self.ids(names);
            self.there_and_back(what, |d| set_enabled_with(d, "zzz", &ids, on, others).unwrap().states);
        }
    }

    /// Two skins of a character on ("Keep both"): turning one off, turning another on, or a parent off with its sub-mod,
    /// each goes back without the character's other skins going off.
    #[test]
    fn undo_and_redo_leave_the_characters_other_skins_alone() {
        let c = Case::new("states-plain", &["Ellen Joe/Maid", "Ellen Joe/Bunny", "Ellen Joe/DISABLED Shark", "Ellen Joe/Ears", "Jane Doe/Gym"]);
        let (bunny, ears, shark) = (c.id("Bunny"), c.id("Ears"), c.id("Shark"));
        update_meta(&c.db.lock().unwrap(), "zzz", &ears, &MetaPatch { parent: Some(bunny.clone()), ..Default::default() }).unwrap();
        // options as the game saved them, and ones that wait in gachamod for a mod that is off
        fs::write(c.t.root.join("ZZMI/d3dx_user.ini"), "[Constants]\r\n$\\mods\\ellen joe\\bunny\\mod.ini\\swapvar = 2\r\n$\\mods\\ellen joe\\maid\\mod.ini\\swapvar = 1\r\n").unwrap();
        stash_vars(&c.db.lock().unwrap(), "zzz", &shark, &[VarValue { ini: "mod.ini".into(), var: "swapvar".into(), value: "3".into() }]).unwrap();
        for running in [false, true] {
            launch::TEST_RUNNING.with(|r| r.set(running));
            c.switch("one of two off", &["Maid"], false, None);
            c.switch("a parent off", &["Bunny"], false, None);
            c.switch("another on", &["Shark"], true, None);
            c.switch("another on next to them", &["Shark"], true, Some(false));
            c.switch("several", &["Maid", "Bunny", "Gym"], false, None);
        }
        launch::TEST_RUNNING.with(|r| r.set(false));
        // what waited for the game to close goes where the game loads it
        game_closed(&c.db.lock().unwrap(), "zzz");
        let user = fs::read_to_string(c.t.root.join("ZZMI/d3dx_user.ini")).unwrap().to_lowercase();
        assert!(user.contains("bunny\\mod.ini\\swapvar = 2") && user.contains("maid\\mod.ini\\swapvar = 1"), "{user}");
    }

    /// Skins that switch in game: the pick, a skin that hides them, "Keep both" (which takes one out of in-game
    /// switching), and the switches of in-game switching itself. Each skin is back in its place, showing or not.
    #[test]
    fn undo_and_redo_put_skins_back_in_their_place_in_game() {
        let mods = ["Ellen Joe/Maid", "Ellen Joe/Bunny", "Ellen Joe/DISABLED Shark", "Ellen Joe/DISABLED Plain", "Jane Doe/Gym", "Jane Doe/DISABLED Coat"];
        let c = Case::new("states-live", &mods);
        // two skins on when they join: only one can show, and Undo turns both on again
        let ellen = c.ids(&["Bunny", "Maid", "Shark"]);
        c.there_and_back("made live", |d| crate::live::add(d, "zzz", &ellen).unwrap().states);
        crate::live::add(&c.db.lock().unwrap(), "zzz", &ellen).unwrap();
        c.switch("another skin picked", &["Shark"], true, None);
        c.switch("none picked", &["Bunny"], false, None);
        c.switch("a plain skin hides them", &["Plain"], true, None);
        c.switch("on next to the one showing", &["Shark"], true, Some(false));
        c.there_and_back("one stopped", |d| crate::live::remove(d, "zzz", &c_id(d, "Maid")).unwrap().states);
        c.there_and_back("the one showing stopped", |d| crate::live::remove(d, "zzz", &c_id(d, "Bunny")).unwrap().states);
        c.there_and_back("all stopped", |d| crate::live::remove(d, "zzz", &ellen).unwrap().states);
        // a skin made a sub-mod leaves its group: the window says where it was (screens/library/actions.ts setParent)
        let (shark, gym, before) = (c.id("Shark"), c.id("Gym"), picture(&c.db));
        let live = crate::live::places(&c.db.lock().unwrap(), "zzz").get(&shark).copied();
        for parent in [gym.as_str(), ""] { update_meta(&c.db.lock().unwrap(), "zzz", &shark, &MetaPatch { parent: Some(parent.into()), ..Default::default() }).unwrap(); }
        assert_ne!(picture(&c.db), before);
        put_back(&c.db, "zzz", &ModStates { mods: vec![ModState { id: shark, name: "Shark".into(), standby: true, live, ..Default::default() }], live_all: None }).unwrap();
        assert_eq!(picture(&c.db), before, "a sub-mod for a moment");
        // the switch for every character: Ellen's three stay live after an Undo, Jane's go back to plain
        c.there_and_back("every character on", |d| crate::live::set_all(d, "zzz", true).unwrap().states);
        crate::live::set_all(&c.db.lock().unwrap(), "zzz", true).unwrap();
        let coat = c.id("Coat");
        crate::live::remove(&c.db.lock().unwrap(), "zzz", std::slice::from_ref(&coat)).unwrap();
        c.there_and_back("every character off", |d| crate::live::set_all(d, "zzz", false).unwrap().states);
        assert!(!crate::live::places(&c.db.lock().unwrap(), "zzz").contains_key(&coat), "taken out by hand before");
    }

    fn c_id(d: &Db, name: &str) -> Vec<String> { vec![by_name(&list(d, "zzz").unwrap(), name).id.clone()] }

    /// Switching to another profile and back, which is how its Undo and Redo go: every mod is as it was, its place in
    /// game, its options and "off with its parent" too.
    #[test]
    fn a_profile_switch_and_back_changes_nothing() {
        let mods = ["Ellen Joe/Maid", "Ellen Joe/Bunny", "Ellen Joe/DISABLED Shark", "Ellen Joe/Ears", "Jane Doe/Gym", "Jane Doe/DISABLED Coat", "Jane Doe/DISABLED Suit"];
        let c = Case::new("states-profiles", &mods);
        let (bunny, ears, coat) = (c.id("Bunny"), c.id("Ears"), c.id("Coat"));
        fs::write(c.t.root.join("ZZMI/d3dx_user.ini"), "[Constants]\r\n$\\mods\\ellen joe\\maid\\mod.ini\\swapvar = 1\r\n").unwrap();
        let d = c.db.lock().unwrap();
        stash_vars(&d, "zzz", &coat, &[VarValue { ini: "mod.ini".into(), var: "swapvar".into(), value: "3".into() }]).unwrap();
        update_meta(&d, "zzz", &ears, &MetaPatch { parent: Some(bunny.clone()), ..Default::default() }).unwrap();
        crate::live::add(&d, "zzz", &["Gym", "Coat", "Suit"].map(|n| c_id(&d, n).remove(0))).unwrap();
        // the sub-mod goes off with its parent, which will bring it back
        set_enabled(&d, "zzz", std::slice::from_ref(&bunny), false).unwrap();
        let first = crate::profiles::list(&d, "zzz").unwrap().remove(0);
        let other = crate::profiles::create(&d, "zzz", "Other", Some(first.id)).unwrap();
        crate::profiles::set_mods(&d, other.id, &["Bunny", "Ears", "Shark", "Coat"].map(|n| c_id(&d, n).remove(0)), true).unwrap();
        crate::profiles::set_mods(&d, other.id, &["Maid", "Gym"].map(|n| c_id(&d, n).remove(0)), false).unwrap();
        drop(d);
        let go = |id: i64| { crate::profiles::activate(&c.db.lock().unwrap(), id).unwrap(); picture(&c.db) };
        let before = picture(&c.db);
        let after = go(other.id);
        assert_ne!(before, after);
        for _ in 0..2 { assert_eq!(go(first.id), before, "back"); assert_eq!(go(other.id), after, "again"); }
    }

    /// What the game's own menu or a scan did since stays, but for the skin the step was about.
    #[test]
    fn undo_leaves_what_happened_since_alone() {
        let c = Case::new("states-since", &["Ellen Joe/Maid", "Ellen Joe/DISABLED Bunny", "Ellen Joe/DISABLED Shark", "Jane Doe/Gym", "Jane Doe/DISABLED Coat"]);
        let (coat, shark) = (c.ids(&["Coat"]), c.ids(&["Shark"]));
        let s = set_enabled(&c.db.lock().unwrap(), "zzz", &coat, true).unwrap().states;
        // both joined in-game switching by themselves, and the game's menu picked another skin of Ellen's
        crate::live::set_all(&c.db.lock().unwrap(), "zzz", true).unwrap();
        set_enabled(&c.db.lock().unwrap(), "zzz", &shark, true).unwrap();
        put_back(&c.db, "zzz", &s.was).unwrap();
        let d = c.db.lock().unwrap();
        let on: Vec<String> = list(&d, "zzz").unwrap().into_iter().filter(|m| m.enabled).map(|m| m.name).collect();
        assert_eq!(on, ["Shark", "Gym"]);
        assert_eq!(crate::live::places(&d, "zzz").len(), 5);
    }

    /// Undo of a pick, when the skin picked before is gone since, for good or into the trash: that can never work.
    #[test]
    fn a_pick_of_a_skin_that_is_gone() {
        for trashed in [false, true] {
            let c = Case::new("states-pick", &["Ellen Joe/Maid", "Ellen Joe/DISABLED Bunny"]);
            let skins = c.ids(&["Maid", "Bunny"]);
            c.db.lock().unwrap().set_setting("trash.days", "14").unwrap();
            crate::live::add(&c.db.lock().unwrap(), "zzz", &skins).unwrap();
            let places = crate::live::places(&c.db.lock().unwrap(), "zzz");
            let pick = |id: &String| crate::live::pick(&c.db.lock().unwrap(), "zzz", places[id].0, places[id].1);
            pick(&skins[1]).unwrap();
            if trashed {
                remove(&c.db.lock().unwrap(), &c.t.root.join("data"), "zzz", &skins[..1], "removed").unwrap();
            } else {
                fs::remove_dir_all(get(&c.db.lock().unwrap(), "zzz", &skins[0]).unwrap().path).unwrap();
                scan(&c.db, "zzz").unwrap();
            }
            assert_eq!(pick(&skins[0]).unwrap_err().kind(), "gone", "trashed: {trashed}");
            assert!(get(&c.db.lock().unwrap(), "zzz", &skins[1]).unwrap().enabled);
        }
    }

    /// The switch for every character with no mod that could switch: the step is only the switch itself.
    #[test]
    fn undo_of_the_switch_alone() {
        let c = Case::new("states-switch", &[]);
        c.there_and_back("every character on", |d| crate::live::set_all(d, "zzz", true).unwrap().states);
        assert!(!crate::live::all_on(&c.db.lock().unwrap(), "zzz"));
    }

    /// A mod whose variants are folders of their own, all of them off by the folder around them.
    #[test]
    fn undo_and_redo_of_a_variant() {
        let c = Case::new("states-variants", &["Ellen Joe/DISABLED Pack/Day", "Ellen Joe/DISABLED Pack/Night", "Ellen Joe/Maid"]);
        c.switch("a variant on", &["Day"], true, None);
        c.switch("the other one next to it", &["Night"], true, Some(false));
        let both = c.ids(&["Day", "Night"]);
        set_enabled_with(&c.db.lock().unwrap(), "zzz", &both, true, Some(false)).unwrap();
        c.switch("one of two off", &["Night"], false, None);
        c.switch("another skin on", &["Maid"], true, None);
    }

    /// Between the step and its Undo, Explorer deleted one mod and renamed or moved others: the deleted one is named once,
    /// the rest go back. With all of them gone the step can never work.
    #[test]
    fn undo_with_mods_gone_or_renamed_in_explorer() {
        let c = Case::new("states-gone", &["Ellen Joe/Maid", "Ellen Joe/Bunny", "Ellen Joe/DISABLED Shark", "Jane Doe/Gym"]);
        let ids = c.ids(&["Maid", "Bunny", "Shark", "Gym"]);
        let s = set_enabled(&c.db.lock().unwrap(), "zzz", &ids[..1], false).unwrap().states;
        let all_off = set_enabled(&c.db.lock().unwrap(), "zzz", &[ids[1].clone(), ids[3].clone()], false).unwrap().states;
        put_back(&c.db, "zzz", &all_off.was).unwrap();
        let mods = c.t.root.join("ZZMI/Mods");
        fs::rename(mods.join("Ellen Joe/DISABLED Maid"), mods.join("Ellen Joe/DISABLED Maid v2")).unwrap();
        put_back(&c.db, "zzz", &s.was).unwrap();
        assert!(mods.join("Ellen Joe/Maid v2/mod.ini").is_file() && get(&c.db.lock().unwrap(), "zzz", &ids[0]).unwrap().enabled);
        // out of the folder while the library read it, and in again since
        let out = c.t.root.join("Maid v2");
        fs::rename(mods.join("Ellen Joe/Maid v2"), &out).unwrap();
        scan(&c.db, "zzz").unwrap();
        fs::rename(&out, mods.join("Ellen Joe/Maid v2")).unwrap();
        put_back(&c.db, "zzz", &s.now).unwrap();
        assert!(mods.join("Ellen Joe/DISABLED Maid v2/mod.ini").is_file());
        put_back(&c.db, "zzz", &s.was).unwrap();

        let s = set_enabled(&c.db.lock().unwrap(), "zzz", &ids, false).unwrap().states;
        fs::remove_dir_all(mods.join("Ellen Joe/DISABLED Bunny")).unwrap();
        fs::create_dir_all(mods.join("Sets")).unwrap();
        fs::rename(mods.join("Jane Doe/DISABLED Gym"), mods.join("Sets/DISABLED Gym")).unwrap();
        let back = put_back(&c.db, "zzz", &s.was).unwrap();
        assert_eq!(back.notes, ["Bunny isn't in the Mods folder any more"]);
        let on: Vec<String> = list(&c.db.lock().unwrap(), "zzz").unwrap().into_iter().filter(|m| m.enabled).map(|m| m.id).collect();
        assert!(on.len() == 2 && on.contains(&ids[0]) && on.contains(&ids[3]), "{on:?}");

        for f in ["Ellen Joe", "Sets"] { fs::remove_dir_all(mods.join(f)).unwrap(); }
        let e = put_back(&c.db, "zzz", &s.now).unwrap_err();
        assert_eq!((e.kind(), e.to_string().contains("aren't in the Mods folder any more")), ("gone", true), "{e}");
    }

    /// A removed mod that showed in game comes back showing: the files come back from the trash, then its state. A
    /// removal changes no other mod, its sub-mod neither.
    #[test]
    fn a_removed_skin_comes_back_showing() {
        let c = Case::new("states-trash", &["Ellen Joe/Maid", "Ellen Joe/DISABLED Bunny", "Ellen Joe/Hair", "Jane Doe/Gym"]);
        c.db.lock().unwrap().set_setting("trash.days", "14").unwrap();
        let (maid, hair) = (c.id("Maid"), c.id("Hair"));
        update_meta(&c.db.lock().unwrap(), "zzz", &hair, &MetaPatch { parent: Some(maid), ..Default::default() }).unwrap();
        let (skins, gone) = (c.ids(&["Maid", "Bunny", "Hair"]), c.ids(&["Maid", "Gym"]));
        crate::live::add(&c.db.lock().unwrap(), "zzz", &skins).unwrap();
        let before = picture(&c.db);
        let s = remove(&c.db.lock().unwrap(), &c.t.root.join("data"), "zzz", &gone, "removed").unwrap().states;
        assert_eq!(s.was.mods.iter().map(|m| m.name.as_str()).collect::<std::collections::BTreeSet<_>>(), ["Gym", "Maid"].into());
        {
            let d = c.db.lock().unwrap();
            for t in trash_list(&d, "zzz").unwrap() { trash_restore(&d, t.id).unwrap(); }
        }
        put_back(&c.db, "zzz", &s.was).unwrap();
        assert_eq!(picture(&c.db), before);
    }
}
