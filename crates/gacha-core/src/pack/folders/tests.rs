use super::*;
use crate::library::CharacterRef;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

struct Pc { root: PathBuf, db: Shared, game: &'static str }
impl Drop for Pc {
    fn drop(&mut self) {
        self.db = Arc::new(Mutex::new(Db::memory().unwrap()));
        let _ = fs::remove_dir_all(&self.root);
    }
}

const ZZZ: &[&str] = &["Ellen Joe", "Jane Doe", "Von Lycaon", "Phoenix Reffaella", "Starlight Billy", "Hoshimi Miyabi", "Nicole Demara", "Burnice White", "Zhu Yuan"];

impl Pc {
    fn new(name: &str, game: &'static str, roster: &[&str]) -> Pc {
        crate::live::draw_later();
        let root = std::env::temp_dir().join(format!("gm-folders-{name}-{}", &library::new_id()[..8]));
        fs::create_dir_all(root.join("imp/Mods")).unwrap();
        let db = Db::open(&root.join("data").join("gachamod.sqlite")).unwrap();
        crate::games::save_paths(&db, game, &crate::games::GamePaths { importer_dir: Some(root.join("imp").to_string_lossy().into()), mods_dir: Some(root.join("imp/Mods").to_string_lossy().into()), ..Default::default() }).unwrap();
        let list: Vec<CharacterRef> = roster.iter().enumerate().map(|(i, n)| CharacterRef { name: n.to_string(), gb_category_id: Some(i as u64 + 1), icon: None }).collect();
        library::characters_sync(&db, game, &list).unwrap();
        Pc { root, db: Arc::new(Mutex::new(db)), game }
    }
    fn mods(&self) -> PathBuf { self.root.join("imp/Mods") }
    fn data(&self) -> PathBuf { self.root.join("data") }
    /// A mod in the library: its folder from Mods, details and files.
    fn put(&self, rel: &str, sc: Sidecar, files: &[(&str, &[u8])]) {
        let dir = self.mods().join(rel);
        for (f, body) in files {
            let p = dir.join(f);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, body).unwrap();
        }
        library::write_sidecar(&dir, &Sidecar { format: 1, id: library::new_id(), ..sc }).unwrap();
    }
    fn list(&self) -> Vec<ModEntry> { library::scan(&self.db, self.game).unwrap() }
    fn req(&self, files: &str, to: &str, dest: &str) -> ExportRequest {
        ExportRequest { game: self.game.into(), scope: "game".into(), files: files.into(), to: to.into(), title: Some("Best of".into()), dest: self.root.join(dest).to_string_lossy().into(), ..Default::default() }
    }
    fn save(&self, files: &str, to: &str, dest: &str) -> PathBuf {
        let (r, _) = crate::progress::counted(|| crate::pack::export(&self.db, &self.req(files, to, dest), &|d, t| assert!(d <= t)).unwrap());
        PathBuf::from(r.path)
    }
    fn drop_in(&self, path: &Path) -> crate::install::InstallOutcome { crate::install::install_local(&self.db, &self.data(), self.game, &[path.to_path_buf()], &[]).unwrap() }
}

fn ini(hash: u32) -> String { format!("[TextureOverrideBody]\nhash = {hash:08x}\nib = ResourceIB\ndrawindexed = auto\n\n[ResourceIB]\ntype = Buffer\nfilename = body.ib\n") }
fn who(name: &str, character: &str, gb: u64, author: &str) -> Sidecar {
    Sidecar {
        name: name.into(), character: Some(character.to_string()).filter(|c| !c.is_empty()),
        source: (gb > 0).then(|| ModSource { site: "gamebanana".into(), mod_id: gb, url: gb_page(gb), submitter: Some(author.into()), ..Default::default() }),
        notes: Some("my own note".into()), tags: vec!["mine".into()], ..Default::default()
    }
}

/// A library with what makes a difference: off, switching in game, parts, two of one name, no link, no character.
fn library_a(pc: &Pc) {
    let i = |h: u32| ini(h).into_bytes();
    pc.put("Ellen Joe/Coca Cola", who("Coca Cola", "Ellen Joe", 11, "Kiwi"), &[("mod.ini", &i(1)), ("body.ib", b"ib"), ("Textures/a.dds", b"dds"), ("desktop.ini", b"junk")]);
    let live = crate::live::wrap(&ini(2), 4, 1).unwrap().unwrap();
    assert!(live.contains("; gachamod:"));
    pc.put("Ellen Joe/DISABLED Maid", who("Maid", "Ellen Joe", 12, "Ren"), &[("mod.ini", live.as_bytes()), ("body.ib", b"ib")]);
    pc.put("Ellen Joe/cola", who("coca cola", "Ellen Joe", 0, ""), &[("mod.ini", &i(3)), ("body.ib", b"other")]);
    pc.put("Jane Doe/Dress", who("Dress: Red/Blue", "Jane Doe", 13, "Kiwi"), &[("Red/mod.ini", &i(4)), ("Red/body.ib", b"r"), ("DISABLED Blue/mod.ini", &i(4)), ("DISABLED Blue/body.ib", b"b")]);
    pc.put("Von Lycaon/Suit", who("Suit", "Von Lycaon", 14, "Moonlit"), &[("mod.ini", &i(5)), ("body.ib", b"ib")]);
    pc.put("Phoenix Reffaella/Coat", who("Coat", "Phoenix Reffaella", 15, "Moonlit"), &[("mod.ini", &i(6)), ("body.ib", b"ib")]);
    pc.put("Other/Clean Screen", who("Clean Screen", "", 16, "Sunfall"), &[("mod.ini", b"[TextureOverrideUI]\nhash = 000000ff\nhandling = skip\n")]);
}

fn files_under(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = walkdir::WalkDir::new(dir).into_iter().flatten().filter(|e| e.file_type().is_file())
        .map(|e| e.path().strip_prefix(dir).unwrap().to_string_lossy().replace('\\', "/")).collect();
    v.sort();
    v
}

type Facts = BTreeMap<String, (Option<String>, Option<u64>, Option<String>, Vec<(String, Vec<u8>)>)>;
/// By name: the character, the page, the author and the files as they go out.
fn facts(mods: &[ModEntry]) -> Facts {
    mods.iter().map(|m| {
        let files = authors_files(Path::new(&m.path)).into_iter().map(|(abs, rel, _)| { let b = fs::read(abs).unwrap(); (rel, crate::live::plain(&b).unwrap_or(b)) }).collect();
        (m.name.clone(), (m.character.clone(), m.source.as_ref().map(|s| s.mod_id), m.source.as_ref().and_then(|s| s.submitter.clone()), files))
    }).collect()
}

#[test]
fn every_table_reads_and_names_folders_windows_takes() {
    for m in managers() {
        assert!(!m.name.is_empty() && (!m.games.is_empty() || !m.names.is_empty()), "{}", m.id);
        assert!(m.games.iter().chain(m.names.keys()).all(|g| crate::games::def(g).is_some()), "{}", m.id);
        for part in m.top.split('/').chain(m.none.split('/')).filter(|p| !p.is_empty()) { assert_eq!(sanitize_name(part), part, "{}", m.id); }
        for (g, names) in &m.names {
            let mut theirs: BTreeMap<String, Vec<&str>> = BTreeMap::new();
            for (ours, f) in names {
                assert_eq!(&sanitize_name(f), f, "{} {g} {ours}", m.id);
                theirs.entry(f.to_lowercase()).or_default().push(ours);
            }
            // one folder for two characters only where the manager has one for both looks of the player's own
            for (f, ours) in theirs.into_iter().filter(|(_, o)| o.len() > 1) { assert!(["rover", "trailblazer", "endministrator"].contains(&f.as_str()), "{} {g} {f}: {ours:?}", m.id); }
        }
    }
}

#[test]
fn a_manager_gets_its_own_folders_and_what_it_doesnt_know_is_marked() {
    let pc = Pc::new("plan", "zzz", ZZZ);
    library_a(&pc);
    pc.list();
    let plan = |to: &str| plan_folders(&lock(&pc.db), &pc.req("zip", to, "x.zip")).unwrap();
    let rows = |to: &str| plan(to).rows.into_iter().map(|r| (r.character.unwrap_or_default(), r.folder, r.sure, r.mods.len())).collect::<Vec<_>>();
    let row = |c: &str, f: &str, sure: bool, n: usize| (c.to_string(), f.to_string(), sure, n);
    assert_eq!(rows(""), [row("Ellen Joe", "Ellen Joe", true, 3), row("Jane Doe", "Jane Doe", true, 1), row("Phoenix Reffaella", "Phoenix Reffaella", true, 1), row("Von Lycaon", "Von Lycaon", true, 1), row("", "Other", true, 1)]);
    assert_eq!(rows("jasm"), [row("Ellen Joe", "character/ellen", true, 3), row("Jane Doe", "character/jane", true, 1), row("Von Lycaon", "character/lycaon", true, 1), row("Phoenix Reffaella", "character/Phoenix Reffaella", false, 1), row("", "character/others", true, 1)]);
    assert_eq!(rows("gmm"), [row("Ellen Joe", "characters/ellen", true, 3), row("Jane Doe", "characters/jane", true, 1), row("Phoenix Reffaella", "characters/Phoenix Reffaella", false, 1), row("Von Lycaon", "characters/von", true, 1), row("", "characters/characters-other", true, 1)]);
    assert_eq!(rows("eous")[4].1, "_uncategorized");
    // GameBanana's names are the manager's own, but only for somebody on GameBanana's list
    assert!(rows("imm").iter().all(|r| r.2));
    assert_eq!(rows("xxmm").iter().map(|r| r.1.as_str()).collect::<HashSet<_>>(), HashSet::from([""]));
    let p = plan("jasm");
    assert_eq!((p.mods, p.left.len()), (7, 0));
    assert!(p.size > 0 && p.managers.iter().any(|m| m.id == "fairy") && p.managers.iter().all(|m| m.id != "aurora"));
    // two of one name, in any case, and a name Windows doesn't take
    assert_eq!(p.rows[0].mods.iter().map(|m| m.to_lowercase()).collect::<HashSet<_>>(), HashSet::from(["coca cola".into(), "coca cola (2)".into(), "maid".into()]));
    assert_eq!(p.rows[1].mods, ["Dress RedBlue"]);
    assert!(plan_folders(&lock(&pc.db), &pc.req("zip", "nobody", "x.zip")).is_err());
}

#[test]
fn names_follow_other_spellings_and_never_a_guess() {
    let pc = Pc::new("names", "ww", &["Rover Female", "Yangyang: Xuanling", "Jinhsi"]);
    let roster = Roster::of(&lock(&pc.db), "ww").unwrap();
    let to = |id: &str, c: &str| folder_of(manager(id).unwrap(), "ww", Some(c), &roster);
    assert_eq!(to("jasm", "jinhsi"), ("character/jinhsi".into(), true));
    assert_eq!(to("jasm", "Rover Female"), ("character/rover".into(), true));
    assert_eq!(to("moddeck", "Rover Female"), ("RoverF".into(), true));
    // no folder can have its colon, so what they call it isn't known
    assert_eq!(to("jasm", "Yangyang: Xuanling"), ("character/Yangyang Xuanling".into(), false));
    assert_eq!(to("imm", "Yangyang: Xuanling"), ("Yangyang Xuanling".into(), false));
    assert_eq!(to("imm", "My OC"), ("My OC".into(), false));
    assert_eq!(to("", "Yangyang: Xuanling"), ("Yangyang Xuanling".into(), true));
}

#[test]
fn files_go_out_as_the_author_made_them() {
    let pc = Pc::new("clean", "zzz", ZZZ);
    library_a(&pc);
    // a picture of the player's over the author's
    pc.put("Ellen Joe/Pic", Sidecar { custom_preview: Some("preview.png".into()), preview_backups: vec!["preview-original.jpg".into()], ..who("Pic", "Ellen Joe", 0, "") },
        &[("mod.ini", ini(9).as_bytes()), ("preview.png", b"mine"), ("preview-original.jpg", b"author"), (".gachamod-code.json", b"{}"), ("Hair/.gachamod.json", b"{}"), ("Hair/a.dds", b"d")]);
    // sounds have a place of their own, which only gachamod puts them in
    pc.put("Other/Voices", Sidecar { goes: Some(crate::model::Goes::Sounds), ..who("Voices", "", 20, "Ren") }, &[("voice.pck", b"p")]);
    pc.list();
    let out = pc.save("folder", "jasm", "packs/Best of");
    assert_eq!(out, pc.root.join("packs/Best of"));
    let all = files_under(&out);
    assert_eq!(all, [
        "Best of (mods and authors).txt",
        "character/Phoenix Reffaella/Coat/body.ib", "character/Phoenix Reffaella/Coat/mod.ini",
        "character/ellen/Coca Cola/Textures/a.dds", "character/ellen/Coca Cola/body.ib", "character/ellen/Coca Cola/mod.ini",
        "character/ellen/Maid/body.ib", "character/ellen/Maid/mod.ini",
        "character/ellen/Pic/Hair/a.dds", "character/ellen/Pic/mod.ini", "character/ellen/Pic/preview.jpg",
        "character/ellen/coca cola (2)/body.ib", "character/ellen/coca cola (2)/mod.ini",
        "character/jane/Dress RedBlue/DISABLED Blue/body.ib", "character/jane/Dress RedBlue/DISABLED Blue/mod.ini",
        "character/jane/Dress RedBlue/Red/body.ib", "character/jane/Dress RedBlue/Red/mod.ini",
        "character/lycaon/Suit/body.ib", "character/lycaon/Suit/mod.ini",
        "character/others/Clean Screen/mod.ini",
    ]);
    assert_eq!(fs::read_to_string(out.join("character/ellen/Maid/mod.ini")).unwrap(), ini(2));
    assert_eq!(fs::read(out.join("character/ellen/Pic/preview.jpg")).unwrap(), b"author");
    let text = fs::read_to_string(out.join("Best of (mods and authors).txt")).unwrap();
    assert!(text.contains("Folder: character/ellen/Coca Cola\r\nMod: Coca Cola\r\nCharacter: Ellen Joe\r\nAuthor: Kiwi\r\nPage: https://gamebanana.com/mods/11\r\n"), "{text}");
    assert!(text.contains("Folder: character/ellen/coca cola (2)\r\nMod: coca cola\r\nCharacter: Ellen Joe\r\nAuthor: not known\r\nPage: not known\r\n"), "{text}");
    // nothing about the sender
    assert!(!text.contains("my own note") && !text.contains("mine") && !text.contains(&*pc.root.to_string_lossy()));
    let plan = plan_folders(&lock(&pc.db), &pc.req("folder", "jasm", "x")).unwrap();
    assert_eq!(plan.left, [LeftOut { name: "Voices".into(), why: "goes".into() }]);
    // the zip holds the same
    let zip = pc.save("zip", "jasm", "Best of.zip");
    let mut names: Vec<String> = entry_names(&mut zip::ZipArchive::new(File::open(zip).unwrap()).unwrap()).into_iter().map(|(_, n)| n).collect();
    names.sort();
    assert_eq!(names, all);
}

#[test]
fn a_pack_is_the_same_mods_again_when_it_comes_back() {
    let a = Pc::new("a", "zzz", ZZZ);
    library_a(&a);
    let was = facts(&a.list());
    assert_eq!(was.len(), 7);
    for to in ["jasm", "gmm", "eous", "xxmm", ""] {
        for files in ["zip", "folder"] {
            let pack = a.save(files, to, &format!("{to}-{files}{}", if files == "zip" { ".zip" } else { "" }));
            let b = Pc::new("b", "zzz", ZZZ);
            let o = b.drop_in(&pack);
            assert!(o.needs_choice.is_none(), "{to} {files}");
            assert_eq!(facts(&b.list()), was, "{to} {files}");
            // a new mod comes in off
            assert!(b.list().iter().all(|m| !m.enabled));
        }
    }
    // one mod keeps its page and its character too
    let id = a.list().iter().find(|m| m.name == "Suit").unwrap().id.clone();
    let one = ExportRequest { scope: "mods".into(), mod_ids: vec![id], ..a.req("zip", "eous", "one.zip") };
    let pack = crate::pack::export(&a.db, &one, &|_, _| {}).unwrap();
    let b = Pc::new("one", "zzz", ZZZ);
    b.drop_in(Path::new(&pack.path));
    assert_eq!(facts(&b.list()), was.into_iter().filter(|(n, _)| n == "Suit").collect::<Facts>());
}

#[test]
fn paks_go_in_auroras_groups_and_come_back() {
    use crate::fixtures::utoc;
    let hero = |who: &str, what: &str| utoc(&[&format!("SilverPalace/Content/ArtRes/CharRes/Hero/{who}/Default/Role/Textures/T_{what}.uasset")]);
    let a = Pc::new("pak-a", "sp", &["Munin", "Alf", "Cordelia"]);
    let set = |dir: &str, sc: Sidecar, table: Vec<u8>| a.put(dir, sc, &[("X_P.pak", b"pak"), ("X_P.utoc", &table), ("X_P.ucas", b"data")]);
    set("Munin/Bunny", who("Bunny", "Munin", 31, "Ren"), hero("Munin", "Body"));
    set("Munin/DISABLED Coat", who("Coat", "Munin", 32, "Ren"), hero("Munin", "Coat"));
    set("Alf/Suit", who("Suit", "Alf", 33, "Kiwi"), hero("Alf", "Body"));
    a.put("Other/Tool", who("Tool", "", 34, "Kiwi"), &[("Win64/tool.asi", b"MZ")]);
    let was = facts(&a.list());
    let code = a.list().iter().any(|m| m.code_only);
    let plan = plan_folders(&lock(&a.db), &a.req("folder", "aurora", "x")).unwrap();
    assert_eq!(plan.rows.iter().map(|r| (r.folder.as_str(), r.sure, r.mods.len())).collect::<Vec<_>>(), [("AU GRP - Alf", true, 1), ("AU GRP - Munin", true, 2)]);
    assert!(code && plan.left == [LeftOut { name: "Tool".into(), why: "code".into() }]);
    let paks: Facts = was.clone().into_iter().filter(|(n, _)| n != "Tool").collect();
    for (to, want) in [("aurora", &paks), ("silverium", &was), ("moddeck", &was)] {
        for files in ["zip", "folder"] {
            let pack = a.save(files, to, &format!("{to}-{files}{}", if files == "zip" { ".zip" } else { "" }));
            let b = Pc::new("pak-b", "sp", &["Munin", "Alf", "Cordelia"]);
            b.drop_in(&pack);
            assert_eq!(&facts(&b.list()), want, "{to} {files}");
        }
    }
    // the same without the text, as somebody who uses Aurora Launcher would pack it
    let pack = a.save("folder", "aurora", "by hand");
    fs::remove_file(pack.join("Best of (mods and authors).txt")).unwrap();
    let b = Pc::new("pak-c", "sp", &["Munin", "Alf", "Cordelia"]);
    b.drop_in(&pack);
    let got: Vec<(String, Option<String>)> = facts(&b.list()).into_iter().map(|(n, f)| (n, f.0)).collect();
    assert_eq!(got, [("Bunny".into(), Some("Munin".into())), ("Coat".into(), Some("Munin".into())), ("Suit".into(), Some("Alf".into()))]);
}

#[test]
fn another_managers_folder_comes_in_mod_by_mod() {
    // JASM's own Mods folder, as fixtures/managers.rs builds it from its code
    let from = Pc::new("jasm", "zzz", ZZZ);
    let (info, list) = crate::fixtures::build_listed(&from.root.join("pc"), "zzz", Some("jasm")).unwrap();
    let theirs = PathBuf::from(info.mods_dir);
    let b = Pc::new("from-jasm", "zzz", ZZZ);
    let o = b.drop_in(&theirs);
    assert!(o.needs_choice.is_none());
    let got: BTreeMap<String, (Option<String>, Option<u64>)> = b.list().into_iter().map(|m| (m.name.clone(), (m.character.clone(), m.source.as_ref().map(|s| s.mod_id)))).collect();
    let want: BTreeMap<String, (Option<String>, Option<u64>)> = list.iter().map(|m| (m.name.clone(), (Some(m.character.to_string()), m.gb))).collect();
    assert_eq!(got, want);

    // folders by character with nothing of a manager in them
    let hand = from.root.join("My mods");
    for (rel, h) in [("ellen/Maid", 1), ("ellen/Bikini", 1), ("ellen/Coat/Red", 1), ("ellen/Coat/Blue", 1), ("Lycaon/Suit", 2)] {
        fs::create_dir_all(hand.join(rel)).unwrap();
        fs::write(hand.join(rel).join("mod.ini"), ini(h)).unwrap();
    }
    let c = Pc::new("by-hand", "zzz", ZZZ);
    c.drop_in(&hand);
    let got: Vec<(String, Option<String>)> = facts(&c.list()).into_iter().map(|(n, f)| (n, f.0)).collect();
    let s = |n: &str, w: &str| (n.to_string(), Some(w.to_string()));
    assert_eq!(got, [s("Bikini", "Ellen Joe"), s("Coat", "Ellen Joe"), s("Maid", "Ellen Joe"), s("Suit", "Von Lycaon")]);
}

#[test]
fn versions_of_one_mod_still_ask() {
    let pc = Pc::new("versions", "zzz", ZZZ);
    let make = |name: &str, list: &[(&str, &str)]| {
        let d = pc.root.join(name);
        for (rel, text) in list { fs::create_dir_all(d.join(rel)).unwrap(); fs::write(d.join(rel).join("mod.ini"), text).unwrap(); }
        d
    };
    let ask = |d: &Path| crate::install::install_local(&pc.db, &pc.data(), "zzz", &[d.to_path_buf()], &[]).unwrap().needs_choice.map(|c| c.len());
    assert_eq!(ask(&make("one", &[("Ellen Joe/Red", &ini(1)), ("Ellen Joe/Blue", &ini(1))])), Some(2));
    // pictures of everybody for the menus are one mod
    let icon = |h: u32| format!("[TextureOverrideIcon]\nhash = {h:08x}\nthis = ResourceIcon\n");
    let (a, b, c) = (icon(1), icon(2), icon(3));
    assert_eq!(ask(&make("icons", &[("Ellen Joe/Round", &a), ("Ellen Joe/Square", &a), ("Jane Doe/Round", &b), ("Von Lycaon/Round", &c)])), Some(4));
}

#[test]
fn a_pack_never_takes_a_place_that_is_taken() {
    let pc = Pc::new("taken", "zzz", ZZZ);
    library_a(&pc);
    pc.list();
    fs::create_dir_all(pc.root.join("out/Mine")).unwrap();
    fs::write(pc.root.join("out/Mine/keep.txt"), "keep").unwrap();
    fs::write(pc.root.join("out/Mine.zip"), "keep").unwrap();
    assert_eq!(pc.save("folder", "", "out/Mine"), pc.root.join("out/Mine (2)"));
    assert_eq!(pc.save("zip", "", "out/Mine.zip"), pc.root.join("out/Mine (2).zip"));
    assert_eq!(files_under(&pc.root.join("out/Mine")), ["keep.txt"]);
    assert_eq!(fs::read_to_string(pc.root.join("out/Mine.zip")).unwrap(), "keep");
    // not among the mods of a game, where all of them would load twice
    let e = crate::pack::export(&pc.db, &pc.req("folder", "", "imp/Mods/Pack"), &|_, _| {}).unwrap_err();
    assert!(e.to_string().contains("Zenless Zone Zero"), "{e}");
    // stopped halfway: nothing stays
    for files in ["zip", "folder"] {
        let e = crate::pack::export(&pc.db, &pc.req(files, "", "stop/Pack.zip"), &|_, _| crate::pack::stop()).unwrap_err();
        assert!(matches!(e, Error::Cancelled), "{e}");
        assert_eq!(fs::read_dir(pc.root.join("stop")).unwrap().count(), 0);
    }
    // a file that can't be read is named
    let gone = pc.list().into_iter().find(|m| m.name == "Suit").unwrap();
    fs::remove_dir_all(&gone.path).unwrap();
    let e = crate::pack::export(&pc.db, &pc.req("zip", "", "x.zip"), &|_, _| {}).unwrap_err();
    assert!(e.to_string().contains("Suit"), "{e}");
}

#[test]
fn the_text_reads_back_and_others_dont() {
    let c = credits("Folder: A/B\r\nMod: Bee: the mod\r\nCharacter: Ellen Joe\r\nAuthor: Kiwi\r\nPage: https://gamebanana.com/mods/12\r\n\r\nFolder: C\nMod: See\nAuthor: not known\nPage: https://example.com/12\n");
    assert_eq!(c, [
        Credit { folder: "A/B".into(), name: "Bee: the mod".into(), character: Some("Ellen Joe".into()), author: Some("Kiwi".into()), page: Some(12) },
        Credit { folder: "C".into(), name: "See".into(), ..Default::default() },
    ]);
    assert!(credits("Install: put the Folder: in Mods\nPage: none\n").is_empty());
}
