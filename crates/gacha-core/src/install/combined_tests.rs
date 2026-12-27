//! Updates of a mod that holds more than its download: mods the player combined with it, folders they put in by hand, and
//! updates cut short by a crash.

use super::tests::{loader_db, Tmp};
use super::*;
use crate::keys::KeyTarget;
use crate::library::{self, MetaPatch};
use crate::model::ModSource;
use crate::profiles;
use std::collections::BTreeMap;

/// A mod that draws one mesh, with a toggle the game saves.
fn skin(name: &str, hash: &str, var: &str) -> String {
    format!("[Constants]\nglobal persist ${var} = 0\n[Key{name}]\nkey = VK_F6\ntype = cycle\n${var} = 0,1\n[TextureOverride{name}Body]\nhash = {hash}\nib = Resource{name}IB\ndrawindexed = auto\n[Resource{name}IB]\nfilename = {name}.ib\n")
}

struct Pc { t: Tmp, db: crate::db::Shared, data: PathBuf, mods: PathBuf }

impl Pc {
    fn new(tag: &str) -> Pc {
        let t = Tmp::new(tag);
        let (db, mods) = loader_db(&t.0);
        Pc { data: t.0.join("data"), t, db, mods }
    }
    fn d(&self) -> crate::db::Guard<'_> { self.db.lock().unwrap() }
    fn meta(name: &str, page: u64, file: u64) -> InstallMeta {
        let source = ModSource { site: "gamebanana".into(), mod_id: page, file_id: Some(file), url: format!("https://gamebanana.com/mods/{page}"), ..Default::default() };
        InstallMeta { name: Some(name.into()), character: Some("Ellen Joe".into()), source: Some(source), version: Some(format!("v{file}")), ..Default::default() }
    }
    fn stage(&self, files: &[(&str, &str)]) -> PathBuf {
        let s = new_staging(&self.data).unwrap();
        for (rel, text) in files {
            let p = s.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, text).unwrap();
        }
        s
    }
    /// Install as the queue does. `pick`: the folders the player picks when asked.
    fn place(&self, meta: &InstallMeta, files: &[(&str, &str)], pick: &[&str]) -> InstallOutcome {
        let s = self.stage(files);
        let o = place(&self.db, &self.data, "zzz", &s, meta, &[]).unwrap();
        let Some(c) = o.needs_choice else { return o };
        assert!(!pick.is_empty(), "asked to pick from {:?}", c.iter().map(|c| &c.label).collect::<Vec<_>>());
        let keys: Vec<String> = c.into_iter().filter(|c| pick.contains(&c.label.as_str())).map(|c| c.key).collect();
        place(&self.db, &self.data, "zzz", &s, meta, &keys).unwrap()
    }
    fn get(&self, name: &str, page: u64, file: u64, files: &[(&str, &str)]) -> String { self.place(&Self::meta(name, page, file), files, &[]).installed.remove(0).id }
    fn update(&self, id: &str, page: u64, file: u64, files: &[(&str, &str)]) -> InstallOutcome { self.update_picking(id, page, file, files, &[]) }
    fn update_picking(&self, id: &str, page: u64, file: u64, files: &[(&str, &str)], pick: &[&str]) -> InstallOutcome {
        let o = self.place(&InstallMeta { replaces: Some(id.into()), ..Self::meta("Cola", page, file) }, files, pick);
        assert_eq!(o.installed.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), [id], "{:?}", o.notes);
        o
    }
    /// A mod of the player's own, made by hand in the Mods folder.
    fn own(&self, rel: &str, files: &[(&str, &str)]) -> String {
        self.write(&self.mods.join(rel), files);
        self.scan().into_iter().find(|m| m.rel_path == rel).unwrap().id
    }
    fn write(&self, dir: &Path, files: &[(&str, &str)]) {
        for (f, text) in files {
            fs::create_dir_all(dir.join(f).parent().unwrap()).unwrap();
            fs::write(dir.join(f), text).unwrap();
        }
    }
    fn scan(&self) -> Vec<ModEntry> { library::scan(&self.db, "zzz").unwrap() }
    fn all_on(&self, ids: &[&str]) {
        let ids: Vec<String> = ids.iter().map(|s| s.to_string()).collect();
        library::set_enabled_with(&self.d(), "zzz", &ids, true, Some(false)).unwrap();
    }
    fn merge(&self, ids: &[&str]) -> String {
        let ids: Vec<String> = ids.iter().map(|s| s.to_string()).collect();
        library::merge(&self.d(), "zzz", &ids).unwrap().changed.remove(0).id
    }
    fn entry(&self, id: &str) -> ModEntry { library::get(&self.d(), "zzz", id).unwrap() }
    fn dir(&self, id: &str) -> PathBuf { PathBuf::from(self.entry(id).path) }
    fn parts(&self, id: &str) -> Vec<(String, bool)> { library::parts(&self.d(), "zzz", id).unwrap().into_iter().map(|p| (p.name, p.enabled)).collect() }
    fn part(&self, id: &str, folder: &str, on: bool) { library::set_part(&self.d(), "zzz", id, folder, on).unwrap(); }
    fn read(&self, id: &str, rel: &str) -> String { fs::read_to_string(self.dir(id).join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}, there is {:#?}", files_in(&self.dir(id)))) }
    fn vars(&self, id: &str) -> BTreeMap<String, String> {
        library::saved_vars(&self.d(), "zzz", id).unwrap().into_iter().map(|v| (format!("{}:{}", v.ini.to_lowercase(), v.var), v.value)).collect()
    }
    fn set_vars(&self, id: &str, vars: &[(&str, &str, &str)]) {
        let v: Vec<crate::ini::VarValue> = vars.iter().map(|(ini, var, value)| crate::ini::VarValue { ini: ini.to_string(), var: var.to_string(), value: value.to_string() }).collect();
        library::stash_vars(&self.d(), "zzz", id, &v).unwrap();
    }
    fn rebind(&self, id: &str, ini: &str, section: &str, key: &str) {
        let target: KeyTarget = serde_json::from_value(serde_json::json!({ "ini": ini, "section": section, "field": "key", "index": 0 })).unwrap();
        crate::keys::rebind(&self.d(), "zzz", id, &target, key).unwrap();
    }
    /// (profile, on or off, "<ini>:<variable>=<value>") of a mod in every profile.
    fn places(&self, id: &str) -> Vec<(String, bool, Vec<String>)> {
        let d = self.d();
        let all = profiles::list(&d, "zzz").unwrap();
        all.into_iter().filter_map(|p| {
            let on: i64 = d.conn.query_row("SELECT enabled FROM profile_mods WHERE profile_id = ?1 AND mod_id = ?2", rusqlite::params![p.id, id], |r| r.get(0)).ok()?;
            let mut st = d.conn.prepare("SELECT ini, var, value FROM profile_vars WHERE profile_id = ?1 AND mod_id = ?2 ORDER BY ini, var").unwrap();
            let vars = st.query_map(rusqlite::params![p.id, id], |r| Ok(format!("{}:{}={}", r.get::<_, String>(0)?.to_lowercase(), r.get::<_, String>(1)?, r.get::<_, String>(2)?))).unwrap().map(|v| v.unwrap()).collect();
            Some((p.name, on != 0, vars))
        }).collect()
    }
    /// A second profile that has the mod on or off, with values of its own.
    fn profile(&self, name: &str, id: &str, on: bool, vars: &[(&str, &str, &str)]) {
        let d = self.d();
        let p = profiles::create(&d, "zzz", name, None).unwrap().id;
        profiles::set_mods(&d, p, &[id.to_string()], on).unwrap();
        for (ini, var, value) in vars { d.conn.execute("INSERT OR REPLACE INTO profile_vars (profile_id, mod_id, ini, var, value) VALUES (?1, ?2, ?3, ?4, ?5)", rusqlite::params![p, id, ini, var, value]).unwrap(); }
    }
    /// That much time passes for everything in the trash, and what is due goes.
    fn later(&self, secs: i64) {
        self.d().conn.execute("UPDATE trash SET removed_at = removed_at - ?1", [secs]).unwrap();
        library::purge_expired(&self.d()).unwrap();
    }
    fn trashed(&self) -> Vec<library::TrashEntry> { library::trash_list(&self.d(), "zzz").unwrap() }
    /// The combined mod of most tests: Cola from GameBanana, the player's own hair, and Shark from another page, which draws
    /// what Cola draws.
    fn cola_hair_shark(&self) -> String {
        let cola = self.get("Cola", 7, 1, COLA1);
        let shark = self.get("Shark", 8, 20, &[("shark.ini", &skin("Shark", "aaaa0001", "fin")), ("Shark.ib", "from another page")]);
        let hair = self.own("Ellen Joe/My hair", &[("hair.ini", &skin("Hair", "bbbb0002", "tint")), ("Hair.ib", "mine"), ("preview.png", "my hair's picture"), ("notes/how I made it.txt", "with Blender")]);
        self.all_on(&[&cola, &hair, &shark]);
        self.merge(&[&cola, &hair, &shark])
    }
}

const COLA1: &[(&str, &str)] = &[("cola.ini", "[Constants]\nglobal persist $cap = 0\n[KeyCap]\nkey = VK_F7\ntype = cycle\n$cap = 0,1\n[TextureOverrideColaBody]\nhash = aaaa0001\nib = ResourceColaIB\ndrawindexed = auto\n[ResourceColaIB]\nfilename = Cola.ib\n"), ("Cola.ib", "v1"), ("only in v1.dds", "x")];
const COLA2: &[(&str, &str)] = &[("cola.ini", "[Constants]\nglobal persist $cap = 0\nglobal persist $ice = 0\n[KeyCap]\nkey = VK_F7\ntype = cycle\n$cap = 0,1\n[TextureOverrideColaBody]\nhash = aaaa0001\nib = ResourceColaIB\ndrawindexed = auto\n[ResourceColaIB]\nfilename = Cola.ib\n"), ("Cola.ib", "v2")];

fn files_in(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = walkdir::WalkDir::new(dir).into_iter().flatten().filter(|e| e.file_type().is_file()).map(|e| rel_key(dir, e.path())).collect();
    v.sort();
    v
}
fn on(v: &[(&str, bool)]) -> Vec<(String, bool)> { v.iter().map(|(n, b)| (n.to_string(), *b)).collect() }
fn kept(notes: &[String]) -> Vec<&str> { notes.iter().map(String::as_str).filter(|n| n.starts_with("Kept ")).collect() }
/// As a gachamod before parts said where they came from left it.
fn forget_origins(dir: &Path) { for f in walkdir::WalkDir::new(dir).into_iter().flatten().filter(|e| e.file_name() == ".gachamod-part.json") { fs::remove_file(f.path()).unwrap(); } }

/// Combining mods keeps them in the other profiles: one that had any of them on has the whole on, with the options it saved.
#[test]
fn other_profiles_keep_mods_that_were_combined() {
    let pc = Pc::new("combprof");
    let cola = pc.get("Cola", 7, 1, COLA1);
    let hair = pc.own("Ellen Joe/My hair", &[("hair.ini", &skin("Hair", "bbbb0002", "tint")), ("Hair.ib", "mine")]);
    pc.profile("Only hair", &hair, true, &[("hair.ini", "tint", "1")]);
    pc.profile("Only Cola", &cola, true, &[("cola.ini", "cap", "1")]);
    pc.profile("Neither", &hair, false, &[]);
    pc.all_on(&[&cola, &hair]);
    let id = pc.merge(&[&cola, &hair]);
    let places = pc.places(&id);
    let of = |name: &str| places.iter().find(|p| p.0 == name).map(|p| (p.1, p.2.clone()));
    assert_eq!(of("Only hair"), Some((true, vec!["my hair/hair.ini:tint=1".to_string()])));
    assert_eq!(of("Only Cola"), Some((true, vec!["cola/cola.ini:cap=1".to_string()])));
    assert_eq!(of("Neither"), Some((false, vec![])));
    if id != hair { assert_eq!(pc.places(&hair), []); }
}

/// The mods combined with one from GameBanana stay through its update, as they were: files, on or off, key changes, options
/// in the game and in each profile, pictures. The player reads which. The copy it replaced is never deleted outright.
#[test]
fn an_update_keeps_the_mods_combined_with_it() {
    let pc = Pc::new("combkeep");
    let id = pc.cola_hair_shark();
    assert_eq!(pc.parts(&id), on(&[("Cola", true), ("My hair", true), ("Shark", false)]));
    let patch = MetaPatch { name: Some("Party Cola".into()), notes: Some("my notes".into()), tags: Some(vec!["fav".into()]), ..Default::default() };
    library::update_meta(&pc.d(), "zzz", &id, &patch).unwrap();
    library::set_preview(&pc.d(), "zzz", &id, b"my picture of all", "png").unwrap();
    pc.rebind(&id, "My hair/hair.ini", "KeyHair", "VK_F9");
    pc.rebind(&id, "Cola/cola.ini", "KeyCap", "VK_F8");
    pc.set_vars(&id, &[("Cola/cola.ini", "cap", "1"), ("My hair/hair.ini", "tint", "1")]);
    pc.profile("Away", &id, false, &[("My hair/hair.ini", "tint", "0"), ("Cola/cola.ini", "cap", "1")]);
    let (rel, vars, places) = (pc.entry(&id).rel_path, pc.vars(&id), pc.places(&id));
    assert_eq!(vars.len(), 2, "{vars:?}");
    assert_eq!(places.len(), 2, "{places:?}");

    let o = pc.update(&id, 7, 2, COLA2);
    assert_eq!(kept(&o.notes), ["Kept My hair and Shark, which you combined with the mod"]);
    assert_eq!(o.notes.len(), 1, "{:?}", o.notes);
    let m = pc.entry(&id);
    assert_eq!((m.name.as_str(), m.rel_path.as_str(), m.enabled, m.version.as_deref(), m.notes.as_deref(), m.tags.as_slice(), m.custom_preview), ("Party Cola", rel.as_str(), true, Some("v2"), Some("my notes"), &["fav".to_string()][..], true));
    assert_eq!(pc.parts(&id), on(&[("Cola", true), ("My hair", true), ("Shark", false)]));
    assert_eq!((pc.read(&id, "Cola/Cola.ib"), pc.read(&id, "My hair/Hair.ib"), pc.read(&id, "DISABLED Shark/Shark.ib")), ("v2".into(), "mine".into(), "from another page".into()));
    assert_eq!((pc.read(&id, "My hair/preview.png"), pc.read(&id, "My hair/notes/how I made it.txt"), pc.read(&id, "preview.png")), ("my hair's picture".into(), "with Blender".into(), "my picture of all".into()));
    assert!(!pc.dir(&id).join("Cola/only in v1.dds").exists(), "what the old version alone had is gone");
    assert!(pc.read(&id, "My hair/hair.ini").contains("VK_F9") && pc.read(&id, "Cola/cola.ini").contains("VK_F8") && pc.read(&id, "Cola/cola.ini").contains("$ice"));
    assert_eq!((pc.vars(&id), pc.places(&id)), (vars, places));
    assert_eq!(pc.scan().len(), 1);
    assert_eq!(pc.scan()[0].id, id);

    // the old copy has the only other copy of the player's own files: past its 10 minutes it goes to the Recycle Bin
    assert_eq!(pc.trashed().len(), 1);
    pc.later(601);
    assert_eq!((pc.trashed().len(), library::binned().len()), (0, 1));

    // and the next update does the same
    let o = pc.update(&id, 7, 3, COLA1);
    assert_eq!(kept(&o.notes), ["Kept My hair and Shark, which you combined with the mod"]);
    assert_eq!((pc.read(&id, "Cola/Cola.ib"), pc.read(&id, "My hair/Hair.ib")), ("v1".into(), "mine".into()));
}

/// Undo of the update (Put back in Trash) brings the old whole back, and going forward again the new one, with the player's
/// parts in both.
#[test]
fn undo_and_redo_of_an_update_keep_every_part() {
    let pc = Pc::new("combundo");
    let id = pc.cola_hair_shark();
    let before = files_in(&pc.dir(&id));
    pc.update(&id, 7, 2, COLA2);
    // the player switches to Shark after the update
    pc.part(&id, "Cola", false);
    pc.part(&id, "DISABLED Shark", true);
    for (ib, version) in [("v1", "v1"), ("v2", "v2"), ("v1", "v1")] {
        let row = pc.trashed()[0].id;
        library::trash_restore(&pc.d(), row).unwrap();
        assert_eq!(pc.entry(&id).version.as_deref(), Some(version));
        assert_eq!(pc.parts(&id), on(&[("Cola", false), ("My hair", true), ("Shark", true)]));
        assert_eq!((pc.read(&id, "DISABLED Cola/Cola.ib"), pc.read(&id, "My hair/Hair.ib"), pc.read(&id, "Shark/Shark.ib")), (ib.into(), "mine".into(), "from another page".into()));
        assert_eq!((pc.trashed().len(), pc.scan().len()), (1, 1));
    }
    let plain = |v: Vec<String>| { let mut v: Vec<String> = v.iter().map(|f| f.replace("DISABLED ", "")).collect(); v.sort(); v };
    assert_eq!(plain(files_in(&pc.dir(&id))), plain(before));
    let o = pc.update(&id, 7, 2, COLA2);
    assert_eq!(kept(&o.notes).len(), 1);
    assert_eq!(pc.parts(&id), on(&[("Cola", false), ("My hair", true), ("Shark", true)]));
}

/// The player renames parts and moves one into a folder of its own in Explorer: the new version still goes where the mod's
/// own part is, under the name the player gave it, and nothing of theirs is lost.
#[test]
fn renamed_and_moved_parts_are_known_again() {
    let pc = Pc::new("combmoved");
    let id = pc.cola_hair_shark();
    let dir = pc.dir(&id);
    fs::rename(dir.join("Cola"), dir.join("The bottle")).unwrap();
    fs::rename(dir.join("My hair"), dir.join("DISABLED Wig")).unwrap();
    fs::create_dir_all(dir.join("Spare")).unwrap();
    fs::rename(dir.join("DISABLED Shark"), dir.join("Spare/Shark")).unwrap();
    pc.scan();
    pc.update(&id, 7, 2, COLA2);
    assert_eq!(pc.parts(&id), on(&[("Spare", true), ("The bottle", true), ("Wig", false)]));
    assert_eq!((pc.read(&id, "The bottle/Cola.ib"), pc.read(&id, "DISABLED Wig/Hair.ib"), pc.read(&id, "Spare/Shark/Shark.ib")), ("v2".into(), "mine".into(), "from another page".into()));
    assert!(!pc.dir(&id).join("Cola").exists());

    // the mod's own part moved too, beside another one
    let dir = pc.dir(&id);
    fs::rename(dir.join("The bottle"), dir.join("Spare/The bottle")).unwrap();
    pc.update(&id, 7, 3, COLA1);
    assert_eq!((pc.read(&id, "Spare/The bottle/Cola.ib"), pc.read(&id, "Spare/Shark/Shark.ib")), ("v1".into(), "from another page".into()));
    assert_eq!(files_in(&pc.dir(&id)).iter().filter(|f| f.ends_with("Cola.ib")).count(), 1);

    // and with its own part deleted by hand, the new version is a part again
    fs::remove_dir_all(pc.dir(&id).join("Spare/The bottle")).unwrap();
    pc.scan();
    pc.update(&id, 7, 2, COLA2);
    assert_eq!((pc.read(&id, "Spare/Shark/Shark.ib"), pc.read(&id, "DISABLED Wig/Hair.ib")), ("from another page".into(), "mine".into()));
    assert_eq!(files_in(&pc.dir(&id)).iter().filter(|f| f.ends_with("Cola.ib")).count(), 1);

    // one part left, and it isn't the mod's: it stays as well
    for f in fs::read_dir(pc.dir(&id)).unwrap().flatten().filter(|f| f.path().is_dir() && f.file_name() != "DISABLED Wig") { fs::remove_dir_all(f.path()).unwrap(); }
    pc.scan();
    pc.update(&id, 7, 3, COLA1);
    assert_eq!(files_in(&pc.dir(&id)).iter().filter(|f| f.ends_with("Cola.ib") || f.ends_with("Hair.ib")).count(), 2, "{:#?}", files_in(&pc.dir(&id)));
}

/// A combined mod combined again, as the one that leads and as one of the others: only the part from the page whose update
/// it is changes, wherever it sits.
#[test]
fn a_combined_mod_in_a_combined_mod() {
    for leads in [true, false] {
        let pc = Pc::new("combnest");
        let inner = pc.cola_hair_shark();
        let hat = pc.get("Hat", 9, 30, &[("hat.ini", &skin("Hat", "cccc0003", "brim")), ("Hat.ib", "hat v1")]);
        pc.all_on(&[&inner, &hat]);
        let id = if leads { pc.merge(&[&inner, &hat]) } else { pc.merge(&[&hat, &inner]) };
        let (page, files): (u64, Vec<(&str, String)>) = if leads { (7, COLA2.iter().map(|(f, t)| (*f, t.to_string())).collect()) } else { (9, vec![("hat.ini", skin("Hat", "cccc0003", "brim")), ("Hat.ib", "hat v2".into())]) };
        let files: Vec<(&str, &str)> = files.iter().map(|(f, t)| (*f, t.as_str())).collect();
        let o = pc.update(&id, page, 40, &files);
        assert_eq!(pc.parts(&id), on(&[("Cola", true), ("Hat", true)]));
        assert_eq!(pc.read(&id, "Cola/Cola/Cola.ib"), if leads { "v2" } else { "v1" });
        assert_eq!(pc.read(&id, "Hat/Hat.ib"), if leads { "hat v1" } else { "hat v2" });
        assert_eq!((pc.read(&id, "Cola/My hair/Hair.ib"), pc.read(&id, "Cola/DISABLED Shark/Shark.ib")), ("mine".into(), "from another page".into()));
        assert_eq!(kept(&o.notes), [if leads { "Kept Hat, My hair, and Shark, which you combined with the mod" } else { "Kept Cola, which you combined with the mod" }]);
    }
}

/// Mods from one page: two folders of one archive are both the mod's, so an update brings both. Another file of the page (an
/// add-on) isn't in the download, so it stays.
#[test]
fn parts_from_the_same_page() {
    let pc = Pc::new("combpage");
    let (red, blue) = (skin("Red", "aaaa0001", "r"), skin("Blue", "dddd0004", "b"));
    let v1 = [("Red/red.ini", red.as_str()), ("Red/Red.ib", "red v1"), ("Blue/blue.ini", blue.as_str()), ("Blue/Blue.ib", "blue v1")];
    // each folder a mod of its own, as when they were downloaded one by one
    let ids = ["Red", "Blue"].map(|f| pc.place(&Pc::meta(f, 7, 1), &v1, &[f]).installed.remove(0).id);
    let addon = pc.get("Ribbon", 7, 5, &[("ribbon.ini", &skin("Ribbon", "eeee0005", "bow")), ("Ribbon.ib", "ribbon")]);
    pc.all_on(&[&ids[0], &ids[1], &addon]);
    let id = pc.merge(&[&ids[0], &ids[1], &addon]);
    pc.part(&id, "Blue", false);
    let v2 = [("Red/red.ini", red.as_str()), ("Red/Red.ib", "red v2"), ("Blue/blue.ini", blue.as_str()), ("Blue/Blue.ib", "blue v2")];
    let o = pc.update(&id, 7, 2, &v2);
    assert_eq!(pc.parts(&id), on(&[("Blue", false), ("Red", true), ("Ribbon", true)]));
    assert_eq!((pc.read(&id, "Red/Red.ib"), pc.read(&id, "DISABLED Blue/Blue.ib"), pc.read(&id, "Ribbon/Ribbon.ib")), ("red v2".into(), "blue v2".into(), "ribbon".into()));
    assert_eq!(kept(&o.notes), ["Kept Ribbon, which you combined with the mod"]);

    // one of the mod's own folders is gone in the next version: asked which to take, and the gone one goes with the old copy
    let v3 = [("Red/red.ini", red.as_str()), ("Red/Red.ib", "red v3"), ("Green/green.ini", &skin("Green", "dddd0004", "g")), ("Green/Green.ib", "green")];
    let o = pc.update_picking(&id, 7, 3, &v3, &["Red", "Green"]);
    assert_eq!(pc.parts(&id), on(&[("Green", true), ("Red", true), ("Ribbon", true)]));
    assert_eq!((pc.read(&id, "Red/Red.ib"), pc.read(&id, "Ribbon/Ribbon.ib")), ("red v3".into(), "ribbon".into()));
    assert_eq!(kept(&o.notes), ["Kept Ribbon, which you combined with the mod"]);
}

/// Two folders of one page put in by a gachamod that didn't note the file: an update has them by their names.
#[test]
fn parts_from_the_same_page_and_nobody_knows_the_file() {
    let pc = Pc::new("combnofile");
    let (red, blue) = (skin("Red", "aaaa0001", "r"), skin("Blue", "dddd0004", "b"));
    let files = |version: &'static str| [("Red/red.ini", red.as_str()), ("Red/Red.ib", version), ("Blue/blue.ini", blue.as_str()), ("Blue/Blue.ib", version)];
    let ids = ["Red", "Blue"].map(|f| pc.place(&Pc::meta(f, 7, 1), &files("v1"), &[f]).installed.remove(0).id);
    for id in &ids {
        let dir = pc.dir(id);
        let mut sc = library::read_sidecar(&dir).unwrap();
        if let Some(s) = &mut sc.source { s.file_id = None; }
        library::write_sidecar(&dir, &sc).unwrap();
    }
    pc.scan();
    pc.all_on(&[&ids[0], &ids[1]]);
    let id = pc.merge(&[&ids[0], &ids[1]]);
    let o = pc.update(&id, 7, 2, &files("v2"));
    assert_eq!((pc.parts(&id), kept(&o.notes).len()), (on(&[("Blue", true), ("Red", true)]), 0));
    assert_eq!((pc.read(&id, "Red/Red.ib"), pc.read(&id, "Blue/Blue.ib")), ("v2".into(), "v2".into()));
}

/// A folder the mod came with and the new version doesn't have goes with the old copy, as ever, and that copy can be
/// downloaded again, so it is deleted. One the player put into the mod's folder by hand stays.
#[test]
fn what_came_with_the_mod_goes_what_was_added_stays() {
    let pc = Pc::new("combgone");
    let (red, icon) = (skin("Red", "aaaa0001", "r"), skin("Icon", "dddd0004", "i"));
    let v1 = [("Red/red.ini", red.as_str()), ("Icon/icon.ini", icon.as_str()), ("read me.txt", "v1")];
    let id = pc.place(&Pc::meta("Pack", 7, 1), &v1, &["Red", "Icon"]).installed.remove(0).id;
    let v2 = [("Red/red.ini", red.as_str()), ("Green/green.ini", &skin("Green", "dddd0004", "g")), ("read me.txt", "v2")];
    let o = pc.update_picking(&id, 7, 2, &v2, &["Red", "Green"]);
    assert_eq!((pc.parts(&id), kept(&o.notes).len(), pc.read(&id, "read me.txt")), (on(&[("Green", true), ("Red", true)]), 0, "v2".into()));
    pc.later(601);
    assert_eq!((pc.trashed().len(), library::binned().len()), (0, 0), "nothing in it that the page doesn't have");

    pc.write(&pc.dir(&id).join("Hand made"), &[("hand.ini", &skin("Hand", "ffff0006", "h")), ("Hand.ib", "mine")]);
    pc.scan();
    let o = pc.update(&id, 7, 3, &v2);
    assert_eq!((pc.parts(&id), pc.read(&id, "Hand made/Hand.ib")), (on(&[("Green", true), ("Hand made", true), ("Red", true)]), "mine".into()));
    assert_eq!(kept(&o.notes), ["Kept Hand made from the old copy. gachamod doesn't know if you added it or the mod brought it"]);
    pc.later(601);
    assert_eq!(library::binned().len(), 1);
}

/// Mods combined before gachamod noted where each part came from: nothing goes that could be the player's, and they read
/// that gachamod can't tell. The part named like the mod, with the same files as the download, is the mod's.
#[test]
fn mods_combined_by_an_older_gachamod_lose_nothing() {
    let pc = Pc::new("combold");
    let id = pc.cola_hair_shark();
    forget_origins(&pc.dir(&id));
    pc.part(&id, "Cola", false);
    let o = pc.update(&id, 7, 2, COLA2);
    assert_eq!(pc.parts(&id), on(&[("Cola", false), ("My hair", true), ("Shark", false)]));
    assert_eq!((pc.read(&id, "DISABLED Cola/Cola.ib"), pc.read(&id, "My hair/Hair.ib"), pc.read(&id, "DISABLED Shark/Shark.ib")), ("v2".into(), "mine".into(), "from another page".into()));
    assert_eq!(kept(&o.notes), ["Kept My hair and Shark from the old copy. gachamod doesn't know if you added them or the mod brought them"]);
    pc.later(601);
    assert_eq!((pc.trashed().len(), library::binned().len()), (0, 1));

    // renamed since, so no part is surely the mod's: all stay, and an old look never draws over the new one
    forget_origins(&pc.dir(&id));
    pc.part(&id, "DISABLED Cola", true);
    fs::rename(pc.dir(&id).join("Cola"), pc.dir(&id).join("Bottle")).unwrap();
    pc.scan();
    let o = pc.update(&id, 7, 3, COLA1);
    assert_eq!(pc.parts(&id), on(&[("Bottle", false), ("Cola", true), ("My hair", true), ("Shark", false)]));
    assert_eq!((pc.read(&id, "DISABLED Bottle/Cola.ib"), pc.read(&id, "Cola/Cola.ib")), ("v2".into(), "v1".into()));
    assert!(kept(&o.notes)[0].starts_with("Kept Bottle, My hair, and Shark from the old copy"), "{:?}", o.notes);
    assert!(o.notes.iter().any(|n| n.starts_with("Turned off 1 part of Cola")), "{:?}", o.notes);
}

/// The same for several folders of an archive with the player's own beside them.
#[test]
fn an_older_mod_with_several_folders_of_its_own() {
    let pc = Pc::new("comboldpack");
    let (red, blue) = (skin("Red", "aaaa0001", "r"), skin("Blue", "dddd0004", "b"));
    let files = |version: &'static str| [("Red/red.ini", red.as_str()), ("Red/Red.ib", version), ("Blue/blue.ini", blue.as_str()), ("Blue/Blue.ib", version)];
    let id = pc.place(&Pc::meta("Pack", 7, 1), &files("v1"), &["Red", "Blue"]).installed.remove(0).id;
    pc.write(&pc.dir(&id).join("DISABLED Mine"), &[("mine.ini", &skin("Mine", "aaaa0001", "m")), ("Mine.ib", "mine")]);
    forget_origins(&pc.dir(&id));
    pc.scan();
    let o = pc.update(&id, 7, 2, &files("v2"));
    assert_eq!(pc.parts(&id), on(&[("Blue", true), ("Mine", false), ("Red", true)]));
    assert_eq!((pc.read(&id, "Red/Red.ib"), pc.read(&id, "Blue/Blue.ib"), pc.read(&id, "DISABLED Mine/Mine.ib")), ("v2".into(), "v2".into(), "mine".into()));
    assert_eq!(kept(&o.notes), ["Kept Mine from the old copy. gachamod doesn't know if you added it or the mod brought it"]);
}

/// An older mod in three folders that comes as one now: nobody can tell that they are the old version, so they stay, off,
/// and don't draw over the new one. What it doesn't draw stays on.
#[test]
fn an_older_mod_whose_folders_became_one() {
    let pc = Pc::new("combone");
    let [body, face, legs, hat] = [("Body", "aaaa0001"), ("Face", "bbbb0002"), ("Legs", "cccc0003"), ("Hat", "dddd0004")].map(|(n, h)| skin(n, h, "x"));
    let id = pc.place(&Pc::meta("Pack", 7, 1), &[("Body/b.ini", &body), ("Face/f.ini", &face), ("Legs/l.ini", &legs)], &["Body", "Face", "Legs"]).installed.remove(0).id;
    pc.write(&pc.dir(&id).join("Hat"), &[("hat.ini", &hat)]);
    forget_origins(&pc.dir(&id));
    pc.scan();
    let o = pc.update(&id, 7, 2, &[("pack.ini", &format!("{body}{face}{legs}"))]);
    assert_eq!(pc.parts(&id), on(&[("Body", false), ("Cola", true), ("Face", false), ("Hat", true), ("Legs", false)]));
    assert_eq!(kept(&o.notes).len(), 1);
    assert!(o.notes.iter().any(|n| n.starts_with("Turned off 3 parts of Pack")), "{:?}", o.notes);
}

/// A combined mod that switches in game (F7): it keeps its place in the menu, and every part is gated, the ones that came
/// along too.
#[test]
fn a_combined_mod_that_switches_in_game() {
    let pc = Pc::new("comblive");
    let id = pc.cola_hair_shark();
    let maid = pc.own("Ellen Joe/Maid", &[("maid.ini", &skin("Maid", "aaaa0001", "m")), ("Maid.ib", "maid")]);
    crate::live::add(&pc.d(), "zzz", &[id.clone(), maid.clone()]).unwrap();
    library::set_enabled(&pc.d(), "zzz", &[id.clone()], true).unwrap();
    let was = crate::live::places(&pc.d(), "zzz");
    assert_eq!(was.len(), 2);
    let gates = |rel: &str| pc.read(&id, rel).matches("; gachamod:begin").count();
    let hair = pc.read(&id, "My hair/hair.ini");
    assert!(gates("My hair/hair.ini") > 0 && gates("Cola/cola.ini") > 0);
    pc.update(&id, 7, 2, COLA2);
    assert_eq!(crate::live::places(&pc.d(), "zzz"), was);
    assert_eq!(pc.read(&id, "My hair/hair.ini"), hair);
    assert!(gates("Cola/cola.ini") > 0 && pc.read(&id, "Cola/cola.ini").contains("$ice"));
    assert!(pc.entry(&id).enabled && pc.entry(&maid).standby);
    // Undo, and a rescan, leave it so
    let row = pc.trashed()[0].id;
    library::trash_restore(&pc.d(), row).unwrap();
    assert_eq!(crate::live::places(&pc.d(), "zzz"), was);
    assert!(gates("Cola/cola.ini") > 0 && pc.read(&id, "My hair/hair.ini") == hair && pc.entry(&id).enabled);
}

/// Mods of games that load `.pak` files: Silver Palace and Neverness to Everness.
#[test]
fn combined_pak_mods() {
    for game in ["sp", "nte"] {
        let t = Tmp::new("combpaks");
        let (data, mods) = (t.0.join("data"), t.0.join("lib"));
        fs::create_dir_all(&mods).unwrap();
        let db = crate::db::Db::memory().unwrap();
        crate::games::save_paths(&db, game, &crate::games::GamePaths { mods_dir: Some(mods.to_string_lossy().into_owned()), ..Default::default() }).unwrap();
        let db = std::sync::Arc::new(std::sync::Mutex::new(db));
        let get = |name: &str, page: u64, replaces: Option<String>, text: &str| {
            let s = new_staging(&data).unwrap();
            for e in ["pak", "utoc", "ucas"] { fs::write(s.join(format!("{name}_P.{e}")), text).unwrap(); }
            place(&db, &data, game, &s, &InstallMeta { replaces, ..Pc::meta(name, page, 1) }, &[]).unwrap()
        };
        let ids = [("Coat", 7), ("Hat", 8)].map(|(n, p)| get(n, p, None, "v1").installed.remove(0).id);
        library::set_enabled_with(&db.lock().unwrap(), game, &ids, true, Some(false)).unwrap();
        let id = library::merge(&db.lock().unwrap(), game, &ids).unwrap().changed.remove(0).id;
        library::set_part(&db.lock().unwrap(), game, &id, "Hat", false).unwrap();
        for old in [false, true] {
            let dir = PathBuf::from(library::get(&db.lock().unwrap(), game, &id).unwrap().path);
            if old { forget_origins(&dir); }
            let o = get("Coat", 7, Some(id.clone()), if old { "v3" } else { "v2" });
            assert_eq!(kept(&o.notes).len(), 1, "{:?}", o.notes);
            let m = library::get(&db.lock().unwrap(), game, &id).unwrap();
            let read = |rel: &str| fs::read_to_string(Path::new(&m.path).join(rel)).unwrap_or_else(|_| panic!("{rel} in {:?}", files_in(Path::new(&m.path))));
            assert_eq!((read("Coat/Coat_P.ucas"), read("DISABLED Hat/Hat_P.ucas")), (if old { "v3" } else { "v2" }.to_string(), "v1".to_string()));
            assert!(m.enabled);
        }
    }
}

/// Mods another manager kept as one, put together by gachamod's offer: Undo of that after an update makes them mods again,
/// each with its files.
#[test]
fn taking_mods_apart_after_an_update() {
    let pc = Pc::new("combapart");
    let (day, extra) = (skin("Day", "aaaa0001", "d"), skin("Extra", "bbbb0002", "e"));
    pc.write(&pc.mods.join("Ellen Joe/Pack"), &[("Day/day.ini", &day), ("Day/Day.ib", "v1"), ("Extra/extra.ini", &extra), ("Extra/Extra.ib", "mine")]);
    pc.scan();
    fs::write(pc.mods.join("Ellen Joe/Pack/mod.json"), r#"{"id":"x","location":"D:/x","modName":"Pack","url":"https://gamebanana.com/mods/7"}"#).unwrap();
    pc.scan();
    let found = library::splits(&pc.d(), "zzz").unwrap();
    assert_eq!(found.len(), 1);
    let done = library::put_together(&pc.db, "zzz", &[found[0].folder.clone()]).unwrap();
    let id = done.mods[0].clone();
    let o = pc.update_picking(&id, 7, 2, &[("Pack v2/Day/day.ini", &day), ("Pack v2/Day/Day.ib", "v2"), ("Pack v2/Night/night.ini", &skin("Night", "aaaa0001", "n"))], &["Day"]);
    assert_eq!((pc.parts(&id), pc.read(&id, "Day/Day.ib"), pc.read(&id, "Extra/Extra.ib")), (on(&[("Day", true), ("Extra", true)]), "v2".into(), "mine".into()));
    assert_eq!(kept(&o.notes).len(), 1);
    library::take_apart(&pc.db, "zzz", &done.undo).unwrap();
    let mut names: Vec<String> = pc.scan().into_iter().map(|m| m.name).collect();
    names.sort();
    assert_eq!(names, ["Day", "Extra"]);
}

/// Removed rather than updated: the player's parts can't be downloaded either, so the files wait for Undo and go to the
/// Recycle Bin, also when files of mods without a link are deleted for good (nobody was asked about this one). Installed
/// again from its page meanwhile, the same.
#[test]
fn a_removed_combined_mod_goes_to_the_recycle_bin() {
    for setting in ["ask", "delete"] {
        let pc = Pc::new("combremoved");
        pc.d().set_setting("trash.unsourced", setting).unwrap();
        let id = pc.cola_hair_shark();
        let gone = || library::remove(&pc.d(), &pc.data, "zzz", &[id.clone()], "removed").unwrap();
        let had = library::binned().len();
        gone();
        assert_eq!(pc.trashed().len(), 1, "{setting}: waits for Undo");
        let row = pc.trashed()[0].id;
        library::trash_restore(&pc.d(), row).unwrap();
        assert_eq!(pc.read(&id, "My hair/Hair.ib"), "mine");
        gone();
        pc.later(601);
        assert_eq!((pc.trashed().len(), library::binned().len()), (0, had + 1), "{setting}");
    }
    let pc = Pc::new("combagain");
    pc.d().set_setting("trash.days", "14").unwrap();
    let id = pc.cola_hair_shark();
    library::remove(&pc.d(), &pc.data, "zzz", &[id.clone()], "removed").unwrap();
    let had = library::binned().len();
    assert_eq!(pc.get("Cola", 7, 1, COLA1), id, "it takes its place again");
    assert_eq!((pc.trashed().len(), library::binned().len()), (0, had + 1));
}

/// A part that can't be copied (a link to another folder in it): the update doesn't go in, and all stays as it was.
#[test]
fn an_update_that_cant_bring_a_part_along_changes_nothing() {
    let pc = Pc::new("combstuck");
    let id = pc.cola_hair_shark();
    // the copy that an earlier update replaced is in the trash, without what the player changed since
    pc.update(&id, 7, 1, COLA1);
    library::set_preview(&pc.d(), "zzz", &id, b"newer picture", "png").unwrap();
    pc.rebind(&id, "Cola/cola.ini", "KeyCap", "VK_F8");
    let far = pc.t.0.join("far");
    pc.write(&far, &[("x.txt", "x")]);
    let link = pc.dir(&id).join("My hair/far");
    #[cfg(windows)]
    let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&link).arg(&far).output().is_ok_and(|o| o.status.success());
    #[cfg(not(windows))]
    let made = std::os::unix::fs::symlink(&far, &link).is_ok();
    assert!(made);
    let before = files_in(&pc.mods);
    let s = pc.stage(COLA2);
    let e = place(&pc.db, &pc.data, "zzz", &s, &InstallMeta { replaces: Some(id.clone()), ..Pc::meta("Cola", 7, 2) }, &[]);
    assert!(e.is_err());
    assert_eq!(files_in(&pc.mods), before);
    assert_eq!((pc.scan().len(), pc.trashed().len(), pc.entry(&id).version.as_deref()), (1, 1, Some("v1")));
    assert_eq!(pc.read(&id, "preview.png"), "newer picture");
    assert!(pc.read(&id, "Cola/cola.ini").contains("VK_F8"));
}

/// The library is read at every moment of an update (Rescan, the watcher): the new copy is never listed as a mod of its own,
/// and the update still ends as it should.
#[test]
fn a_scan_during_an_update() {
    let pc = Pc::new("combscan");
    let id = pc.cola_hair_shark();
    let db = pc.db.clone();
    let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let all = seen.clone();
    CUT.with(|c| *c.borrow_mut() = Some(Box::new(move |at| {
        let names: Vec<String> = library::scan(&db, "zzz").unwrap().into_iter().map(|m| m.folder).collect();
        all.borrow_mut().push((at, names));
    })));
    pc.update(&id, 7, 2, COLA2);
    CUT.with(|c| *c.borrow_mut() = None);
    assert_eq!(seen.borrow().len(), 5);
    assert!(seen.borrow().iter().all(|(_, names)| names.len() < 2 && !names.iter().any(|n| n.contains("gachamod"))), "{seen:?}");
    assert_eq!((pc.scan().len(), pc.read(&id, "Cola/Cola.ib"), pc.read(&id, "My hair/Hair.ib"), pc.entry(&id).enabled), (1, "v2".into(), "mine".into(), true));
}

// ── cut short ──

/// All the player has of a mod, and what is in its folder.
fn picture(pc: &Pc, id: &str) -> String {
    let m = pc.entry(id);
    let places = crate::live::places(&pc.d(), "zzz").get(id).copied();
    format!("{} {} on={} standby={} notes={:?} tags={:?} fav={} picture={} live={places:?} vars={:?} profiles={:?} parts={:?} key={}", m.name, m.rel_path, m.enabled, m.standby, m.notes, m.tags, m.favorite,
        m.custom_preview, pc.vars(id), pc.places(id), pc.parts(id), files_in(&pc.dir(id)).iter().filter(|f| f.ends_with(".ini")).map(|f| pc.read(id, f)).filter(|t| t.contains("VK_F8")).count())
}

/// gachamod or the PC goes off at any moment of an update: the next start has one mod, the old one or the new one, with its
/// name, notes, tags, options, keys, picture and places. Also when the old copy's 10 minutes are over by then.
#[test]
fn an_update_cut_short_is_finished_or_taken_back() {
    for combined in [false, true] {
        for live in [false, true] {
            for at in ["next to the old copy", "ready", "old copy gone", "in place", "listed"] {
                let what = format!("combined {combined}, live {live}, cut {at}");
                let pc = Pc::new("cut");
                let id = if combined { pc.cola_hair_shark() } else { let id = pc.get("Cola", 7, 1, COLA1); pc.all_on(&[&id]); id };
                let ini = if combined { "Cola/cola.ini" } else { "cola.ini" };
                let patch = MetaPatch { name: Some("Party Cola".into()), notes: Some("mine".into()), tags: Some(vec!["fav".into()]), favorite: Some(true), ..Default::default() };
                library::update_meta(&pc.d(), "zzz", &id, &patch).unwrap();
                library::set_preview(&pc.d(), "zzz", &id, b"my picture", "png").unwrap();
                pc.rebind(&id, ini, "KeyCap", "VK_F8");
                pc.set_vars(&id, &[(ini, "cap", "1")]);
                pc.profile("Away", &id, false, &[(ini, "cap", "1")]);
                if live { crate::live::add(&pc.d(), "zzz", &[id.clone()]).unwrap(); library::set_enabled(&pc.d(), "zzz", &[id.clone()], true).unwrap(); }
                let was = picture(&pc, &id);

                let s = pc.stage(COLA2);
                CUT.with(|c| *c.borrow_mut() = Some(Box::new(move |now| assert!(now != at, "cut {at}"))));
                let update = InstallMeta { replaces: Some(id.clone()), ..Pc::meta("Cola", 7, 2) };
                let died = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| place(&pc.db, &pc.data, "zzz", &s, &update, &[]))).is_err();
                CUT.with(|c| *c.borrow_mut() = None);
                assert!(died, "{what}: went through");

                // the next start: what is due in the trash goes, and the library is read. While another mod is being placed (the
                // tests beside this one do) the update waits, out of sight, and the next one placed takes it up
                pc.later(3600);
                let mut mods = pc.scan();
                if half_done(&pc.d(), "zzz", &id) {
                    assert!(mods.len() < 2, "{what}: {mods:?}");
                    { let _one = PLACING.lock().unwrap_or_else(|e| e.into_inner()); update::take_up(&pc.db, "zzz"); }
                    pc.later(3600);
                    mods = pc.scan();
                }
                assert_eq!(mods.len(), 1, "{what}: {:?}", mods.iter().map(|m| (&m.name, &m.rel_path)).collect::<Vec<_>>());
                assert_eq!(mods[0].id, id, "{what}");
                assert_eq!(picture(&pc, &id), was, "{what}");
                let version = pc.entry(&id).version;
                assert_eq!(version.as_deref(), Some(if ["next to the old copy", "ready"].contains(&at) { "v1" } else { "v2" }), "{what}");
                assert_eq!(pc.read(&id, if combined { "Cola/Cola.ib" } else { "Cola.ib" }), version.unwrap(), "{what}");
                assert!(!files_in(&pc.mods).iter().any(|f| f.contains("gachamod update")), "{what}: {:#?}", files_in(&pc.mods));
                assert!(!combined || pc.read(&id, "My hair/Hair.ib") == "mine", "{what}");
                // and the update works from there
                pc.update(&id, 7, 2, COLA2);
                assert_eq!(picture(&pc, &id), was, "{what}, again");
                pc.later(3600);
                assert_eq!((pc.scan().len(), pc.trashed().len()), (1, 0), "{what}");
            }
        }
    }
}

/// "Update" handed a file of the page that is only an extra: the mod stays, and the extra goes in beside it.
#[test]
fn a_file_with_none_of_the_mods_parts_never_takes_its_place() {
    let pc = Pc::new("onlyapart");
    let body = [("Fox/Fox.ini", skin("Fox", "aaaa0001", "coat")), ("Fox/Fox.ib", "i".repeat(9000)), ("Fox/1.dds", "d".into())];
    let body: Vec<(&str, &str)> = body.iter().map(|(p, t)| (*p, t.as_str())).collect();
    let id = pc.get("Fox", 7, 1, &body);
    let update = |file: u64, name: &str, files: &[(&str, &str)]| {
        let mut meta = InstallMeta { replaces: Some(id.clone()), ..Pc::meta("Fox", 7, file) };
        meta.source.as_mut().unwrap().file_name = Some(name.into());
        pc.place(&meta, files, &[])
    };
    let icons = [("Icon/Icons.ini", "[TextureOverrideA]\nhash = 24d78191\nthis = ResourceA\n[ResourceA]\nfilename = 24d78191.dds\n"), ("Icon/24d78191.dds", "p")];
    let one_ini = [("Art.ini", "[ShaderOverride Art]\nhash = 892fed88d6c0149f\nchecktextureoverride = ps-t1\n")];
    // names like "1.dds" are in every mod
    let glow = [("glow/1.ini", "[TextureOverrideHair]\nhash = 53cdac6c\nrun = CommandListSkinTexture\n[TextureOverride1]\nhash = 5f107420\nthis = Resource1\n[Resource1]\nfilename = 1.dds\n"), ("glow/1.dds", "p")];
    let sword = skin("Sword", "bbbb0002", "glow");
    let weapon = [("Sword/Sword.ini", sword.as_str()), ("Sword/Sword.ib", "i")];
    for (file, name, files) in [(2, "icon.rar", &icons[..]), (3, "art.zip", &one_ini[..]), (4, "glow.rar", &glow[..]), (5, "sword.zip", &weapon[..])] {
        let o = update(file, name, files);
        assert!(o.beside && o.installed.len() == 1 && o.installed[0].id != id, "{name}: {:?}", o.notes);
        assert!(o.notes.iter().any(|n| n == "Fox stays as it was, because this file has none of the mod's parts"), "{name}: {:?}", o.notes);
        assert!(pc.scan().iter().find(|m| m.id == id).is_some_and(|m| Path::new(&m.path).join("Fox.ib").is_file()), "{name}");
    }
    // a new version still takes its place: by its mesh after new names, by its files after a game update changed every hash
    let (v2, v3) = (skin("Kitsune", "aaaa0001", "coat"), skin("Fox", "cccc0003", "coat"));
    for (file, files) in [(6, vec![("K/K.ini", v2.as_str()), ("K/Kitsune.ib", "i")]), (8, vec![("Fox/Fox.ini", v2.as_str()), ("Fox/Fox.ib", "i"), ("Fox/Kitsune.ib", "i")]), (9, vec![("Fox/Fox.ini", v3.as_str()), ("Fox/Fox.ib", "i")])] {
        let o = update(file, "fox_new.zip", &files);
        assert!(!o.beside && o.installed[0].id == id, "{file}: {:?}", o.notes);
    }
}

/// One page with the usual look and the official outfit, as a player gets them: both are on, share the face and the keys, and never show
/// at once. Two for the same look are a conflict as ever.
#[test]
fn two_looks_of_a_character_are_no_conflict() { for pages in [[9, 9, 9], [9, 10, 11]] { two_looks(pages); } }

fn two_looks(pages: [u64; 3]) {
    let pc = Pc::new("twolooks");
    let ini = |hashes: &[&str]| {
        let bodies: String = hashes.iter().enumerate().map(|(i, h)| format!("[TextureOverrideBody{i}]\nhash = {h}\nib = ResourceB\ndrawindexed = auto\n$active = 1\n")).collect();
        format!("[Constants]\nglobal persist $top = 0\nglobal $active = 0\n[Present]\npost $active = 0\n[KeyTop]\ncondition = $active == 1\nkey = alt VK_DOWN\ntype = cycle\n$top = 0,1\n{bodies}[TextureOverrideFace]\nhash = 507384ea\nps-t0 = ResourceF\n[ResourceB]\nfilename = b.ib\n[ResourceF]\nfilename = f.dds\n")
    };
    let get = |name: &str, file: u64, hashes: &[&str]| {
        let meta = InstallMeta { character: Some("Yuzuha Ukinami".into()), ..Pc::meta(name, pages[file as usize - 1], file) };
        pc.place(&meta, &[("m.ini", ini(hashes).as_str()), ("b.ib", "i"), ("f.dds", "d")], &[]).installed.remove(0).id
    };
    let (usual, outfit, other) = (get("Usual", 1, &["5144c409", "73757570"]), get("Outfit", 2, &["a8de520e", "b298482d"]), get("Other", 3, &["5144c409"]));
    let state = |on: &[&String]| {
        library::set_enabled_with(&pc.d(), "zzz", &[usual.clone(), outfit.clone(), other.clone()], false, Some(false)).unwrap();
        library::set_enabled_with(&pc.d(), "zzz", &on.iter().map(|s| s.to_string()).collect::<Vec<_>>(), true, Some(false)).unwrap();
        let counts = |l: Vec<ModEntry>| on.iter().map(|id| l.iter().find(|m| m.id == **id).unwrap().conflicts).collect::<Vec<_>>();
        let now = counts(library::list(&pc.d(), "zzz").unwrap());
        assert_eq!(counts(pc.scan()), now, "the scan says the same");
        assert_eq!(crate::ini::conflicts(&pc.d(), "zzz").unwrap().len() as u32, now[0], "Problems says the same");
        (now, on.iter().map(|id| crate::ini::inspect(&pc.d(), "zzz", id).unwrap().conflicts.len()).collect::<Vec<_>>(), crate::keys::clashes(&pc.d(), "zzz").unwrap().len())
    };
    assert_eq!(state(&[&usual, &outfit]), (vec![0, 0], vec![0, 0], 0));
    assert_eq!(state(&[&usual, &other]), (vec![1, 1], vec![1, 1], 1), "two for the usual look");
}
