//! A library sent to another PC and compared there mod by mod: files, on or off, details, options, keys, parts,
//! sub-mods, live switching and profiles. PC A holds one mod of each kind a player can have. The downloads of a link
//! list come from `Shelf`, each mod as its author shipped it, so nothing here goes online.
//! `GACHAMOD_REAL=<copy> cargo test -p gacha-core --lib -- --ignored --nocapture pack::trip` does the same with a copy
//! of a real library (work/build/onscreen/tools/mklib.py makes one).

mod stays;

use super::*;
use crate::install::{place, place_all};
use crate::library::MetaPatch;
use crate::model::{ModSource, ProfilePatch};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Condvar, Mutex};

struct Pc { pub root: PathBuf, pub db: Shared }
impl Drop for Pc {
    fn drop(&mut self) {
        self.db = Arc::new(Mutex::new(Db::memory().unwrap()));
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// How many of these tests run now. Every install waits for the one before it (`install::PLACING`), so with twenty of them at once each
/// takes minutes: they take turns, four at a time.
static RUNNING: (Mutex<usize>, Condvar) = (Mutex::new(0), Condvar::new());
struct Turn;
impl Turn {
    fn wait() -> Turn {
        let mut n = RUNNING.1.wait_while(RUNNING.0.lock().unwrap(), |n| *n >= 4).unwrap();
        *n += 1;
        Turn
    }
}
impl Drop for Turn { fn drop(&mut self) { *RUNNING.0.lock().unwrap() -= 1; RUNNING.1.notify_one(); } }

/// Run a test in a thread of its own and fail it three minutes after its turn came, so a wait that never ends doesn't hold up everybody.
fn in_time(test: impl FnOnce() + Send + 'static) {
    let _turn = Turn::wait();
    let (tx, rx) = std::sync::mpsc::channel();
    let t = std::thread::spawn(move || { test(); let _ = tx.send(()); });
    match rx.recv_timeout(std::time::Duration::from_secs(180)) {
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => panic!("not done after 3 minutes"),
        _ => if let Err(why) = t.join() { std::panic::resume_unwind(why) },
    }
}

impl Pc {
    pub fn new(name: &str, games: &[&str], live: bool) -> Pc {
        crate::live::draw_later();
        let root = std::env::temp_dir().join(format!("gm-trip-{name}-{}", &library::new_id()[..8]));
        let db = Db::open(&root.join("data").join("gachamod.sqlite")).unwrap();
        for g in games {
            let imp = root.join(g);
            fs::create_dir_all(imp.join("Mods")).unwrap();
            crate::games::save_paths(&db, g, &crate::games::GamePaths { importer_dir: Some(imp.to_string_lossy().into()), mods_dir: Some(imp.join("Mods").to_string_lossy().into()), ..Default::default() }).unwrap();
            db.set_setting(&format!("{g}.liveAll"), if live { "1" } else { "0" }).unwrap();
        }
        Pc { root, db: Arc::new(Mutex::new(db)) }
    }
    pub fn data(&self) -> PathBuf { self.root.join("data") }
    /// The database. A call that asks for it while its own line holds it already fails here, and says where.
    #[track_caller]
    pub fn db(&self) -> crate::db::Guard<'_> {
        for _ in 0..500 {
            if let Ok(g) = self.db.try_lock() { return g; }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("the database is held already");
    }
    pub fn mods(&self, game: &str) -> Vec<ModEntry> { library::list(&self.db(), game).unwrap() }
    pub fn named(&self, game: &str, name: &str) -> ModEntry {
        self.mods(game).into_iter().find(|m| m.name == name).unwrap_or_else(|| panic!("no {name} in {game}"))
    }
    fn on(&self, game: &str, name: &str, on: bool) {
        let id = self.named(game, name).id;
        library::set_enabled_with(&self.db(), game, &[id], on, Some(false)).unwrap();
    }
    fn meta(&self, game: &str, name: &str, patch: MetaPatch) {
        let id = self.named(game, name).id;
        library::update_meta(&self.db(), game, &id, &patch).unwrap();
    }
}

/// GameBanana as this test has it: a file's id, its page, its name, and what is in the archive.
#[derive(Clone)]
struct Page { pub mod_id: u64, pub name: String, pub files: Vec<(String, Vec<u8>)> }
type Shelf = BTreeMap<u64, Page>;

fn source(shelf: &Shelf, file: u64) -> ModSource {
    let p = &shelf[&file];
    ModSource { site: "gamebanana".into(), mod_id: p.mod_id, file_id: Some(file), url: gb_page(p.mod_id), submitter: Some("Author".into()), file_name: Some(p.name.clone()), remote_updated: Some(1000 + file as i64) }
}

fn answers(shelf: &Shelf) -> HashMap<u64, resolve::RemoteMod> {
    let mut out: HashMap<u64, resolve::RemoteMod> = HashMap::new();
    for (id, p) in shelf {
        let m = out.entry(p.mod_id).or_insert_with(|| resolve::RemoteMod { id: p.mod_id, ..Default::default() });
        m.files.push(resolve::RemoteFile { id: *id, name: p.name.clone(), size: 10, added: 1000 + *id as i64, ..Default::default() });
    }
    out
}

fn unpack(shelf: &Shelf, file: u64, to: &Path) {
    for (rel, bytes) in &shelf[&file].files {
        let p = to.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, bytes).unwrap();
    }
}

/// An ini as mods have them: a toggle with a saved value, a key and a model.
fn ini(hash: &str) -> Vec<u8> {
    format!("; an author's note\r\n[Constants]\r\nglobal persist $coat = 0\r\nglobal persist $hat = 0\r\n\r\n[KeyCoat]\r\nkey = VK_DOWN\r\ntype = cycle\r\n$coat = 0,1,2\r\n\r\n[KeyHat]\r\nkey = VK_LEFT\r\ntype = cycle\r\n$hat = 0,1\r\n\r\n[TextureOverrideBody]\r\nhash = {hash}\r\nmatch_first_index = 0\r\nib = ResourceBody\r\nif $coat == 1\r\n  ps-t0 = ResourceCoat\r\nendif\r\n\r\n[ResourceBody]\r\ntype = Buffer\r\nfilename = body.ib\r\n\r\n[ResourceCoat]\r\nfilename = coat.dds\r\n").into_bytes()
}

fn plain(dir: &str, hash: &str) -> Vec<(String, Vec<u8>)> {
    let at = |f: &str| if dir.is_empty() { f.to_string() } else { format!("{dir}/{f}") };
    vec![(at("mod.ini"), ini(hash)), (at("body.ib"), hash.repeat(300).into_bytes()), (at("coat.dds"), vec![7u8; 5000]), (at("preview.png"), b"\x89PNG the author's".to_vec())]
}

/// Install a file from the shelf the way the queue does.
fn get(pc: &Pc, shelf: &Shelf, game: &str, file: u64, name: &str, character: &str, choose: &[&str], all: bool) -> String {
    let stage = pc.data().join("staging").join(library::new_id());
    unpack(shelf, file, &stage);
    let meta = InstallMeta { name: Some(name.into()), character: (!character.is_empty()).then(|| character.into()), source: Some(source(shelf, file)), version: Some("1.2".into()), ..Default::default() };
    let choose: Vec<String> = choose.iter().map(|s| s.to_string()).collect();
    let o = if all { place_all(&pc.db, &pc.data(), game, &stage, &meta) } else { place(&pc.db, &pc.data(), game, &stage, &meta, &choose) }.unwrap();
    assert_eq!(o.installed.len(), 1, "{name}: {:?} {:?}", o.notes, o.needs_choice);
    o.installed[0].id.clone()
}

/// A mod of the player's own, from no page.
fn own(pc: &Pc, game: &str, folder: &str, name: &str, hash: &str) {
    let dir = pc.root.join(game).join("Mods").join(folder);
    for (rel, bytes) in plain("", hash) { let p = dir.join(rel); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, bytes).unwrap(); }
    library::add_folder(&pc.db(), game, &dir, Some(Sidecar { format: 1, name: name.into(), ..Default::default() })).unwrap();
}

fn pick(pc: &Pc, game: &str, name: &str, var: &str, value: &str) {
    let m = pc.named(game, name);
    let ini = ini::mod_inis(Path::new(&m.path)).into_iter().next().unwrap().1.replace('\\', "/");
    let db = pc.db();
    let mut v = library::saved_vars(&db, game, &m.id).unwrap();
    v.retain(|x| x.var != var);
    v.push(VarValue { ini, var: var.into(), value: value.into() });
    library::stash_vars(&db, game, &m.id, &v).unwrap();
}

/// PC A: every kind of mod and profile, in two games. Every test sends from the same one (none changes it), since making
/// it takes seconds. Its folder outlives the run, so a later run takes it away once nobody can be using it.
fn pc_a() -> (&'static Pc, &'static Shelf) {
    static A: std::sync::OnceLock<(Pc, Shelf)> = std::sync::OnceLock::new();
    let a = A.get_or_init(|| {
        let left = |e: &fs::DirEntry| e.file_name().to_string_lossy().starts_with("gm-trip-a-") && e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t.as_secs() > 2 * 3600);
        for old in fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten().filter(left) { let _ = fs::remove_dir_all(old.path()); }
        make_pc_a()
    });
    (&a.0, &a.1)
}

fn make_pc_a() -> (Pc, Shelf) {
    let a = Pc::new("a", &["zzz", "gi"], true);
    let mut s = Shelf::new();
    let mut page = |file: u64, mod_id: u64, name: &str, files: Vec<(String, Vec<u8>)>| { s.insert(file, Page { mod_id, name: name.into(), files }); };
    page(101, 1, "coca.zip", plain("", "aa000001"));
    page(102, 2, "hair.zip", plain("Hair", "aa000002"));
    page(103, 3, "bunny.zip", plain("Bunny", "aa000001"));
    page(104, 4, "ears.zip", plain("Ears", "aa000004"));
    let season = [("Pack/Red", "aa000005"), ("Pack/Blue", "aa000005"), ("Pack/Hat", "aa000006")];
    page(105, 5, "season.zip", season.iter().flat_map(|(d, h)| plain(d, h)).collect());
    page(106, 6, "looks.zip", ["Looks/A", "Looks/B"].iter().flat_map(|d| { let mut p = plain(d, "aa000007"); p.push((format!("{d}/{}.txt", d.rsplit('/').next().unwrap()), b"x".to_vec())); p }).collect());
    page(109, 9, "red.zip", plain("Red", "aa000009"));
    page(110, 9, "blue.zip", plain("Blue", "aa00000a"));
    page(111, 11, "suit.zip", plain("Suit", "aa00000b"));
    page(112, 12, "keys.zip", plain("Keys", "aa00000c"));
    page(201, 21, "raiden.zip", plain("Raiden", "bb000001"));
    page(202, 22, "hutao.zip", plain("Hu Tao", "bb000002"));

    get(&a, &s, "zzz", 101, "Coca Cola", "Ellen Joe", &[], false);
    get(&a, &s, "zzz", 102, "Cola Hair", "Ellen Joe", &[], false);
    get(&a, &s, "zzz", 103, "Bunny", "Jane Doe", &[], false);
    get(&a, &s, "zzz", 104, "Bunny Ears", "Jane Doe", &[], false);
    get(&a, &s, "zzz", 105, "Season Pack", "Yanagi", &[], true);
    get(&a, &s, "zzz", 106, "Looks", "Nicole Demara", &["Looks/B"], false);
    get(&a, &s, "zzz", 109, "Red version", "Burnice White", &[], false);
    get(&a, &s, "zzz", 110, "Blue version", "Caesar King", &[], false);
    get(&a, &s, "zzz", 111, "Suit", "Ellen Joe", &[], false);
    get(&a, &s, "zzz", 112, "Quiet Keys", "Lycaon", &[], false);
    own(&a, "zzz", "Mine/Swimsuits/Homemade", "Homemade", "aa0000e1");
    own(&a, "zzz", "雨の日/冬服 ❄️ 套装", "雨の日 ☔ 冬服", "aa0000e2");
    get(&a, &s, "gi", 201, "Raiden Kimono", "Raiden Shogun", &[], false);
    get(&a, &s, "gi", 202, "Hu Tao Winter", "Hu Tao", &[], false);
    for g in ["zzz", "gi"] { library::scan(&a.db, g).unwrap(); }

    // sub-mods: one that is on with its parent, one that went off with it
    let (cola, bunny) = (a.named("zzz", "Coca Cola").id, a.named("zzz", "Bunny").id);
    a.meta("zzz", "Cola Hair", MetaPatch { parent: Some(cola), ..Default::default() });
    a.meta("zzz", "Bunny Ears", MetaPatch { parent: Some(bunny), ..Default::default() });
    for m in ["Coca Cola", "Cola Hair", "Bunny", "Bunny Ears", "Season Pack", "Red version", "Quiet Keys", "Homemade"] { a.on("zzz", m, true); }
    for m in ["Bunny", "Suit", "Looks", "Blue version", "雨の日 ☔ 冬服"] { a.on("zzz", m, false); }
    a.on("gi", "Raiden Kimono", true);

    // details
    a.meta("zzz", "Coca Cola", MetaPatch { tags: Some(vec!["summer".into(), "夏".into()]), notes: Some("mine, don't touch\nsecond line".into()), favorite: Some(true), nsfw: Some(true), ..Default::default() });
    a.meta("zzz", "Suit", MetaPatch { outfit: Some("default".into()), no_auto_fix: Some(true), ..Default::default() });
    a.meta("zzz", "Homemade", MetaPatch { character: Some("Yanagi".into()), notes: Some("made by me".into()), tags: Some(vec!["own".into()]), ..Default::default() });
    for (m, b) in [("Coca Cola", &b"\x89PNG my own picture"[..]), ("Homemade", &b"\x89PNG my drawing"[..])] {
        let id = a.named("zzz", m).id;
        library::set_preview(&a.db(), "zzz", &id, b, "png").unwrap();
    }

    // options, keys and parts
    pick(&a, "zzz", "Coca Cola", "coat", "2");
    pick(&a, "zzz", "Bunny", "coat", "1");
    pick(&a, "zzz", "Homemade", "hat", "1");
    pick(&a, "zzz", "雨の日 ☔ 冬服", "coat", "1");
    let key = |m: &str| { let m = a.named("zzz", m); let ini = ini::mod_inis(Path::new(&m.path)).into_iter().next().unwrap().1; (m.id, ini) };
    for m in ["Coca Cola", "Homemade"] {
        let (id, ini) = key(m);
        crate::keys::rebind(&a.db(), "zzz", &id, &crate::keys::KeyTarget { ini, section: "KeyCoat".into(), field: "key".into(), index: 0 }, "VK_F6").unwrap();
    }
    let (id, ini) = key("Quiet Keys");
    crate::keys::set_off(&a.db(), "zzz", &id, &ini, "KeyHat", true).unwrap();
    crate::keys::on_screen(&a.db(), "zzz", &id, true, None).unwrap();
    let season = a.named("zzz", "Season Pack");
    for (part, on) in [("Red", false), ("Blue", true), ("Hat", false)] {
        let p = library::parts(&a.db(), "zzz", &season.id).unwrap().into_iter().find(|p| p.name == part).unwrap();
        library::set_part(&a.db(), "zzz", &season.id, &p.folder, on).unwrap();
    }

    // profiles: the one in use, one with other mods, an empty one, and a picture of the player's own as icon and banner
    let (pic, face) = (a.root.join("banner of mine.png"), a.root.join("face.png"));
    fs::write(&pic, b"\x89PNG banner").unwrap();
    fs::write(&face, b"\x89PNG face").unwrap();
    let first = profiles::list(&a.db(), "zzz").unwrap()[0].id;
    profiles::update(&a.db(), first, &ProfilePatch { name: Some("Story".into()), icon: Some("icon:star".into()), color: Some("#ff8800".into()), banner: Some(pic.to_string_lossy().into()), description: Some("For the story".into()), hotkey: Some("Ctrl+Alt+1".into()), hidden: None }).unwrap();
    let night = profiles::create(&a.db(), "zzz", "Night 🌙", None).unwrap().id;
    let (on, off) = (["Bunny", "Suit"].map(|m| a.named("zzz", m).id), ["Coca Cola", "Cola Hair"].map(|m| a.named("zzz", m).id));
    profiles::set_mods(&a.db(), night, &on, true).unwrap();
    profiles::set_mods(&a.db(), night, &off, false).unwrap();
    profiles::update(&a.db(), night, &ProfilePatch { icon: Some(format!("img:{}", face.display())), hotkey: Some("Ctrl+Alt+2".into()), ..Default::default() }).unwrap();
    let none: HashMap<String, bool> = a.mods("zzz").into_iter().map(|m| (m.id, false)).collect();
    profiles::create_with(&a.db(), "zzz", "Vanilla", &none).unwrap();
    for g in ["zzz", "gi"] { library::scan(&a.db, g).unwrap(); }
    (a, s)
}

/// What a player has of each mod, by its name, and of each profile. Two PCs with the same facts look the same.
type Facts = BTreeMap<String, BTreeMap<String, String>>;

fn facts(pc: &Pc, game: &str) -> Facts {
    let mods = pc.mods(game);
    let db = pc.db();
    let names: HashMap<&str, &str> = mods.iter().map(|m| (m.id.as_str(), m.name.as_str())).collect();
    let live = crate::live::groups_by_mod(&db, game);
    let mut out = Facts::new();
    for m in &mods {
        let dir = PathBuf::from(&m.path);
        let sc = library::read_sidecar(&dir).unwrap_or_default();
        let mut f = BTreeMap::new();
        let mut add = |k: &str, v: String| { f.insert(k.to_string(), v); };
        add("on", m.enabled.to_string());
        add("standby", m.standby.to_string());
        add("live", live.contains_key(&m.id).to_string());
        add("folder", clean_rel(&m.rel_path));
        add("character", m.character.clone().unwrap_or_default());
        add("tags", m.tags.join("|"));
        add("notes", m.notes.clone().unwrap_or_default());
        add("favourite", m.favorite.to_string());
        add("nsfw", m.nsfw.to_string());
        add("version", m.version.clone().unwrap_or_default());
        add("source", m.source.as_ref().map(|s| format!("{} {:?} {:?}", s.mod_id, s.file_id, s.submitter)).unwrap_or_default());
        add("outfit", format!("{:?} {}", m.outfit, m.outfit_set));
        add("no auto fix", m.no_auto_fix.to_string());
        add("sub-mod of", m.parent.as_deref().map(|p| names.get(p).copied().unwrap_or("a mod that isn't here").to_string()).unwrap_or_default());
        add("off with parent", sc.off_with_parent.to_string());
        add("own picture", sc.custom_preview.as_ref().and_then(|p| fs::read(dir.join(p)).ok()).map(|b| hex::encode(b)).unwrap_or_default());
        add("parts", library::parts_in(&dir).iter().map(|p| format!("{}={}", p.name, p.enabled)).collect::<Vec<_>>().join(", "));
        add("keys", format!("{:?}", crate::keys::shared_changes(&dir)));
        let mut v: Vec<String> = library::saved_vars(&db, game, &m.id).unwrap().into_iter().map(|v| format!("{}:{}={}", v.ini.to_lowercase().replace('\\', "/"), v.var, v.value)).collect();
        v.sort();
        add("options", v.join(", "));
        for (abs, rel, _) in mod_files(&dir) {
            let bytes = fs::read(&abs).unwrap();
            let gated = rel.ends_with(".ini") && crate::live::plain(&bytes).is_some();
            // a mod whose draws wait for a number nothing on this PC sets shows nothing in game
            if gated && !live.contains_key(&m.id) { add("in the game", "never shows".into()); }
            use sha2::Digest;
            // without gachamod's lines an ini has the author's, some in another place
            let bytes = if !rel.ends_with(".ini") { bytes } else {
                let mut lines: Vec<Vec<u8>> = crate::live::plain(&bytes).unwrap_or(bytes).split(|b| *b == b'\n').map(|l| l.trim_ascii().to_vec()).filter(|l| !l.is_empty() && !l.starts_with(b"; gachamod")).collect();
                lines.sort();
                lines.join(&b'\n')
            };
            add(&format!("file {rel}"), hex::encode(&sha2::Sha256::digest(&bytes)[..6]));
        }
        let mut key = m.name.clone();
        while out.contains_key(&key) { key.push_str(" (again)"); }
        out.insert(key, f);
    }
    drop(db);
    let list = profiles::list(&pc.db(), game).unwrap();
    for p in list {
        let snap = profiles::snapshot(&pc.db(), p.id).unwrap();
        let pic = |s: &str| if !s.contains(['/', '\\']) { s.to_string() } else { fs::read(s).ok().filter(|_| Path::new(s).starts_with(&pc.root)).map_or("a file that isn't here".into(), |b| String::from_utf8_lossy(&b).into_owned()) };
        let on: BTreeSet<&str> = snap.mods.iter().filter(|m| m.enabled).map(|m| names.get(m.mod_id.as_str()).copied().unwrap_or("?")).collect();
        let mut vars: Vec<String> = snap.vars.iter().filter_map(|v| Some(format!("{}:{}:{}={}", names.get(v.mod_id.as_str())?, v.ini.to_lowercase().replace('\\', "/"), v.var, v.value))).collect();
        vars.sort();
        let f = BTreeMap::from([
            ("in use".to_string(), p.active.to_string()), ("icon".into(), p.icon.as_deref().map(|i| pic(i.strip_prefix("img:").unwrap_or(i))).unwrap_or_default()),
            ("colour".into(), p.color.unwrap_or_default()), ("banner".into(), p.banner.as_deref().map(pic).unwrap_or_default()), ("description".into(), p.description.unwrap_or_default()),
            ("hotkey".into(), p.hotkey.unwrap_or_default()), ("mods on".into(), on.into_iter().collect::<Vec<_>>().join(", ")),
            // the profile in use has its mods' options as they are now, which each mod says
            ("options".into(), if p.active { String::new() } else { vars.join(", ") }),
        ]);
        out.insert(format!("profile {}", p.name), f);
    }
    out
}

/// Every difference, one line each. `only`: the names the file was to bring (None: everything A has).
fn differences(a: &Facts, b: &Facts, only: Option<&[&str]>) -> Vec<String> {
    let mut out = Vec::new();
    for (name, want) in a.iter().filter(|(n, _)| only.is_none_or(|o| o.contains(&n.as_str()))) {
        let Some(have) = b.get(name) else { out.push(format!("{name}: isn't there")); continue };
        for k in want.keys().chain(have.keys()).collect::<BTreeSet<_>>() {
            let (x, y) = (want.get(k).map(String::as_str).unwrap_or("-"), have.get(k).map(String::as_str).unwrap_or("-"));
            if x != y { let cut = |s: &str| s.chars().take(160).collect::<String>(); out.push(format!("{name}: {k}: {} -> {}", cut(x), cut(y))); }
        }
    }
    for name in b.keys().filter(|n| !a.contains_key(*n)) { out.push(format!("{name}: is new here")); }
    out
}

/// Import a file and let its downloads arrive. What the player reads or is asked on the way comes back.
fn open(b: &Pc, shelf: &Shelf, path: &Path, opts: &ImportOptions) -> (ImportResult, Vec<String>) {
    let mut r = import(&b.db, path, opts, &|_, _| {}).unwrap();
    let mut said = r.notes.clone();
    let mut reqs = std::mem::take(&mut r.downloads);
    said.extend(resolve::apply(&mut reqs, &answers(shelf), &HashSet::new()));
    let mut q = crate::queue::Queue::default();
    // gachamod restarts before anything has come
    let items: Vec<_> = reqs.into_iter().map(|x| q.add(serde_json::from_str(&serde_json::to_string(&x).unwrap()).unwrap())).collect();
    r.queued = items.len() as u32;
    for i in &q.items {
        let stage = b.data().join("staging").join(format!("dl-{}", i.id));
        unpack(shelf, i.req.file_id, &stage);
        let o = place(&b.db, &b.data(), &i.req.game, &stage, &i.req.meta, &[]).unwrap();
        said.extend(o.notes);
        if let Some(c) = o.needs_choice {
            said.push(format!("asked which folders of {} to take", i.name()));
            let all: Vec<String> = c.into_iter().map(|c| c.key).collect();
            said.extend(place(&b.db, &b.data(), &i.req.game, &stage, &i.req.meta, &all).unwrap().notes);
        }
        let _ = fs::remove_dir_all(&stage);
    }
    (r, said)
}

fn send(a: &Pc, req: ExportRequest, name: &str) -> PathBuf {
    let dest = a.root.join(format!("{name}-{}.gmod", &library::new_id()[..8]));
    export(&a.db, &ExportRequest { dest: dest.to_string_lossy().into(), include_vars: req.include_vars, ..req }, &|_, _| {}).unwrap();
    dest
}

#[test]
#[ignore]
fn look() {
    let (a, shelf) = pc_a();
    let (za, ga) = (facts(&a, "zzz"), facts(&a, "gi"));
    if std::env::var_os("GM_FACTS").is_some() { println!("{za:#?}\n{ga:#?}"); }
    for live in [true, false] {
        for files in ["links", "unlinked", "files"] {
            for scope in ["game", "all"] {
                let b = Pc::new("b", &["zzz", "gi"], live);
                let p = send(&a, ExportRequest { game: "zzz".into(), scope: scope.into(), files: files.into(), include_vars: true, ..Default::default() }, &format!("{files}-{scope}"));
                let (r, said) = open(&b, &shelf, &p, &into("file", None));
                println!("\n=== {scope} / {files} / live on B: {live}: {} bytes, added {}, queued {}, missing {:?}", fs::metadata(&p).unwrap().len(), r.added.len(), r.queued, r.missing);
                for s in said { println!("  said: {s}"); }
                for d in differences(&za, &facts(&b, "zzz"), None) { println!("  zzz {d}"); }
                if scope == "all" { for d in differences(&ga, &facts(&b, "gi"), None) { println!("  gi {d}"); } }
            }
        }
    }
}

fn whole(scope: &str, files: &str) -> ExportRequest { ExportRequest { game: "zzz".into(), scope: scope.into(), files: files.into(), include_vars: true, ..Default::default() } }
fn into(kind: &str, id: Option<i64>) -> ImportOptions { ImportOptions { into: Destination { kind: kind.into(), id, name: "Party".into() }, ..Default::default() } }
fn with_profiles() -> ImportOptions { ImportOptions { switch: true, ..into("file", None) } }

/// Everything a player has set up arrives, however the mods are sent, and in a game that switches skins without a reload
/// as well as in one that doesn't. A mod with no link stays home from a file of links, and is named.
#[test]
fn a_library_arrives_with_links() { in_time(|| arrives("links")) }
#[test]
fn a_library_arrives_with_links_and_files() { in_time(|| arrives("unlinked")) }
#[test]
fn a_library_arrives_with_all_files() { in_time(|| arrives("files")) }

fn arrives(files: &str) {
    let (a, shelf) = pc_a();
    let (za, ga) = (facts(&a, "zzz"), facts(&a, "gi"));
    let homemade = ["Homemade", "雨の日 ☔ 冬服"];
    for live in [true, false] {
        let b = Pc::new("b", &["zzz", "gi"], live);
        let p = send(&a, whole("all", files), &format!("{files}-{live}"));
        let (r, said) = open(&b, &shelf, &p, &with_profiles());
        assert_eq!(r.missing.len(), if files == "links" { 2 } else { 0 });
        assert!(said.is_empty(), "{files}: {said:?}");
        // in-game switching is a choice of each PC, and what stands ready for it follows
        let of_the_pc = |d: &String| [": live: ", ": standby: "].iter().any(|k| d.contains(k));
        for m in b.mods("zzz").iter().filter(|m| m.parent.is_none()) { assert_eq!(crate::live::groups_by_mod(&b.db(), "zzz").contains_key(&m.id), live, "{}", m.name); }
        let gone = |d: &String| files == "links" && homemade.iter().any(|h| d.starts_with(h) || d.contains(&format!("{h}:")) || d.contains("mods on") && d.contains(h));
        let left: Vec<String> = differences(&za, &facts(&b, "zzz"), None).into_iter().filter(|d| !of_the_pc(d) && !gone(d)).collect();
        assert!(left.is_empty(), "{files}, live {live}: {left:#?}");
        let left: Vec<String> = differences(&ga, &facts(&b, "gi"), None).into_iter().filter(|d| !of_the_pc(d)).collect();
        assert!(left.is_empty(), "{files}, live {live}: {left:#?}");
    }
}

fn on_now(pc: &Pc) -> BTreeSet<String> { pc.mods("zzz").into_iter().filter(|m| m.enabled).map(|m| m.name).collect() }
fn set<const N: usize>(n: [&str; N]) -> BTreeSet<String> { n.iter().map(|s| s.to_string()).collect() }

/// PC B with a mod of its own that is on for the same character as the sender's, and a profile of its own.
fn pc_b(live: bool) -> (Pc, i64) {
    let b = Pc::new("b", &["zzz"], live);
    own(&b, "zzz", "Ellen Joe/Mine", "Mine", "aa000001");
    b.meta("zzz", "Mine", MetaPatch { character: Some("Ellen Joe".into()), ..Default::default() });
    let p = profiles::list(&b.db(), "zzz").unwrap()[0].id;
    profiles::update(&b.db(), p, &ProfilePatch { name: Some("My own".into()), ..Default::default() }).unwrap();
    b.on("zzz", "Mine", true);
    (b, p)
}

/// A friend's profile goes in beside the player's own, which comes back as it was: none of the friend's mods in it.
#[test]
fn the_players_own_profile_stays_theirs() { in_time(|| {
    let (a, shelf) = pc_a();
    let story = profiles::list(&a.db(), "zzz").unwrap().into_iter().find(|p| p.active).unwrap();
    for live in [true, false] {
        for files in ["links", "files"] {
            let (b, mine) = pc_b(live);
            let p = send(&a, ExportRequest { profile_id: Some(story.id), ..whole("profile", files) }, "story");
            let (r, _) = open(&b, &shelf, &p, &with_profiles());
            assert!(r.profile_id.is_some() && !on_now(&b).contains("Mine"), "{:?}", on_now(&b));
            assert!(on_now(&b).contains("Coca Cola"));
            let made = profiles::get(&b.db(), r.profile_id.unwrap()).unwrap();
            assert_eq!((made.name.as_str(), made.hotkey), ("Story", None), "a friend's hotkey isn't taken over");
            profiles::activate(&b.db(), mine).unwrap();
            assert_eq!(on_now(&b), set(["Mine"]), "live {live}, {files}");
        }
    }
}) }

/// What is on here stays as it is until the player says so: with the friend's profile only added, with mods and no
/// profile, and with a mod that takes the place of the player's own copy.
#[test]
fn an_import_changes_nothing_that_is_on() { in_time(|| {
    let (a, shelf) = pc_a();
    let story = profiles::list(&a.db(), "zzz").unwrap().into_iter().find(|p| p.active).unwrap().id;
    let cola = a.named("zzz", "Coca Cola").id;
    for (live, files) in [(true, "files"), (false, "links")] {
        let (b, mine) = pc_b(live);
        let rows = |b: &Pc| { let s = profiles::snapshot(&b.db(), mine).unwrap(); (s.profile.active, s.mods.into_iter().filter(|m| m.enabled).map(|m| m.mod_id).collect::<Vec<_>>()) };
        let before = rows(&b);
        let p = send(&a, ExportRequest { profile_id: Some(story), ..whole("profile", files) }, "story");
        let (r, _) = open(&b, &shelf, &p, &into("file", None));
        assert_eq!((on_now(&b), rows(&b), r.profile_id), (set(["Mine"]), before.clone(), None), "live {live}, {files}");
        profiles::activate(&b.db(), r.offer.unwrap()).unwrap();
        assert!(on_now(&b).contains("Coca Cola") && !on_now(&b).contains("Mine"));

        let (b, _) = pc_b(live);
        let p = send(&a, ExportRequest { mod_ids: vec![cola.clone(), a.named("zzz", "Suit").id], ..whole("mods", files) }, "two");
        let (r, _) = open(&b, &shelf, &p, &Default::default());
        assert_eq!((b.mods("zzz").len(), on_now(&b)), (3, set(["Mine"])), "live {live}, {files}");
        assert_eq!(r.on, if files == "files" { vec![cola.clone()] } else { vec![] });
        b.on("zzz", "Coca Cola", true);
        let was = on_now(&b);
        let (r, _) = open(&b, &shelf, &p, &ImportOptions { on_existing: "replace".into(), ..Default::default() });
        assert_eq!((on_now(&b), r.replaced.len() + r.queued as usize), (was, 2), "live {live}, {files}");
    }
}) }

/// Turned on by the player, a friend's mod takes the place of the character's other skin like any mod.
#[test]
fn a_friends_mod_turned_on_takes_the_place_of_the_same_skin() { in_time(|| {
    let (a, shelf) = pc_a();
    let ids = vec![a.named("zzz", "Coca Cola").id, a.named("zzz", "Suit").id];
    let p = send(&a, ExportRequest { mod_ids: ids, ..whole("mods", "files") }, "two");
    for live in [true, false] {
        let (b, _) = pc_b(live);
        let (r, said) = open(&b, &shelf, &p, &Default::default());
        assert_eq!((r.added.len(), said), (2, vec![]));
        library::set_enabled(&b.db(), "zzz", &r.on, true).unwrap();
        assert_eq!(on_now(&b), set(["Coca Cola"]), "live {live}");
    }
}) }

/// A file opened twice changes nothing the second time, and a new PC's empty "Default" doesn't pile up beside the
/// sender's.
/// A ReShade preset lies in Mods under another name (placed.rs): one with a page and one of the player's own arrive the same.
#[test]
fn a_mod_for_another_place_arrives() { in_time(|| {
    let (a, mut shelf) = (Pc::new("placed", &["zzz"], false), Shelf::new());
    shelf.insert(301, Page { mod_id: 31, name: "warm.zip".into(), files: vec![("Look/Warm.ini".into(), b"Techniques=Tint@Tint.fx\r\n".to_vec()), ("Look/readme.txt".into(), b"x".to_vec())] });
    get(&a, &shelf, "zzz", 301, "Warm", "", &[], false);
    let own = a.root.join("zzz/Mods/Cold");
    fs::create_dir_all(own.join("presets")).unwrap();
    fs::write(own.join("presets/Cold.ini.gachamod"), "Techniques=Tint@Tint.fx\r\n").unwrap();
    library::add_folder(&a.db(), "zzz", &own, Some(Sidecar { format: 1, name: "Cold".into(), goes: Some(crate::model::Goes::Reshade), ..Default::default() })).unwrap();
    for files in ["unlinked", "files"] {
        let path = send(&a, whole("game", files), files);
        let b = Pc::new("placedb", &["zzz"], false);
        let (_, said) = open(&b, &shelf, &path, &into("file", None));
        let have = |pc: &Pc| pc.mods("zzz").iter().map(|m| (m.name.clone(), format!("{:?}", m.goes), m.ini_count, walkdir::WalkDir::new(&m.path).sort_by_file_name().into_iter().flatten().filter(|e| e.file_type().is_file()).map(|e| e.path().strip_prefix(&m.path).unwrap().to_string_lossy().replace('\\', "/")).collect::<Vec<_>>())).collect::<BTreeSet<_>>();
        assert_eq!(have(&b), have(&a), "{files}: {said:?}");
        let names: Vec<_> = have(&b).into_iter().map(|(n, goes, inis, files)| (n, goes, inis, files.into_iter().filter(|f| f.contains(".ini")).collect::<Vec<_>>())).collect();
        let is = |n: &str| (n.to_string(), "Some(Reshade)".to_string(), 0, vec![format!("presets/{n}.ini.gachamod")]);
        assert_eq!(names, [is("Cold"), is("Warm")], "{files}: {said:?}");
    }
}) }

#[test]
fn opening_a_file_twice_adds_nothing() { in_time(|| {
    let (a, shelf) = pc_a();
    let b = Pc::new("b", &["zzz", "gi"], true);
    for g in ["zzz", "gi"] { assert_eq!(profiles::list(&b.db(), g).unwrap()[0].name, "Default"); }
    let p = send(&a, whole("all", "unlinked"), "all");
    open(&b, &shelf, &p, &with_profiles());
    let first = (facts(&b, "zzz"), facts(&b, "gi"));
    let names = |g: &str| profiles::list(&b.db(), g).unwrap().into_iter().map(|p| p.name).collect::<Vec<_>>();
    assert_eq!((names("zzz"), names("gi")), (vec!["Story".to_string(), "Night 🌙".into(), "Vanilla".into()], vec!["Default".to_string()]));
    let (r, _) = open(&b, &shelf, &p, &with_profiles());
    assert_eq!((r.added.len(), r.queued, r.profiles.len(), r.skipped), (0, 0, 0, 14));
    assert_eq!((facts(&b, "zzz"), facts(&b, "gi")), first);
}) }

/// Of the two mods of one page, the one that is here is the one that counts as here.
#[test]
fn a_pages_other_mod_still_comes() { in_time(|| {
    let (a, shelf) = pc_a();
    let b = Pc::new("b", &["zzz"], false);
    get(&b, &shelf, "zzz", 110, "Blue version", "Caesar King", &[], false);
    let ids = ["Red version", "Blue version"].map(|n| a.named("zzz", n).id).to_vec();
    let p = send(&a, ExportRequest { mod_ids: ids, ..whole("mods", "links") }, "both");
    let seen = inspect(&b.db(), &p).unwrap();
    assert_eq!(seen.mods.iter().map(|m| (m.name.as_str(), m.existing.is_some())).collect::<Vec<_>>(), [("Red version", false), ("Blue version", true)]);
    let (r, _) = open(&b, &shelf, &p, &Default::default());
    assert_eq!((r.queued, r.skipped, b.mods("zzz").len()), (1, 1, 2));
    assert_eq!(b.named("zzz", "Red version").source.unwrap().file_id, Some(109));
}) }

/// A sub-mod finds its parent by the id it has here, and one that came without it is a mod of its own.
#[test]
fn sub_mods_find_their_parent() { in_time(|| {
    let (a, shelf) = pc_a();
    let (cola, hair) = (a.named("zzz", "Coca Cola").id, a.named("zzz", "Cola Hair").id);
    for files in ["links", "files"] {
        let b = Pc::new("b", &["zzz"], false);
        let here = get(&b, &shelf, "zzz", 101, "Coca Cola", "Ellen Joe", &[], false);
        assert_ne!(here, cola);
        let p = send(&a, ExportRequest { mod_ids: vec![cola.clone(), hair.clone()], ..whole("mods", files) }, "pair");
        open(&b, &shelf, &p, &Default::default());
        assert_eq!(b.named("zzz", "Cola Hair").parent, Some(here), "{files}");
        let c = Pc::new("c", &["zzz"], false);
        let p = send(&a, ExportRequest { mod_ids: vec![hair.clone()], ..whole("mods", files) }, "alone");
        open(&c, &shelf, &p, &Default::default());
        assert_eq!(c.named("zzz", "Cola Hair").parent, None, "{files}");
    }
}) }

/// Another profile picked while the downloads run: a mod goes in off when that one doesn't have it.
#[test]
fn a_download_follows_the_profile_in_use() { in_time(|| {
    let (a, shelf) = pc_a();
    let (b, mine) = pc_b(false);
    let p = send(&a, whole("game", "links"), "zzz");
    let mut r = import(&b.db, &p, &with_profiles(), &|_, _| {}).unwrap();
    profiles::activate(&b.db(), mine).unwrap();
    let mut reqs = std::mem::take(&mut r.downloads);
    resolve::apply(&mut reqs, &answers(&shelf), &HashSet::new());
    for (i, q) in reqs.iter().enumerate() {
        let stage = b.data().join("staging").join(format!("dl-{i}"));
        unpack(&shelf, q.file_id, &stage);
        let o = place(&b.db, &b.data(), "zzz", &stage, &q.meta, &[]).unwrap();
        assert!(!o.installed[0].enabled, "{}", o.installed[0].name);
    }
    assert_eq!(on_now(&b), set(["Mine"]));
    profiles::activate(&b.db(), r.profile_id.unwrap()).unwrap();
    assert!(on_now(&b).is_superset(&set(["Coca Cola", "Cola Hair", "Season Pack"])), "{:?}", on_now(&b));
}) }

/// PC B with, beside `pc_b`'s, a mod of the same character that changes other parts and one of another character, both on
/// too, and a second profile with the same mods on.
fn pc_c(live: bool) -> (Pc, i64, i64) {
    let (b, mine) = pc_b(live);
    for (name, who, hash) in [("Shoes", "Ellen Joe", "aa0000f1"), ("Boots", "Yanagi", "aa0000f2")] {
        own(&b, "zzz", &format!("{who}/{name}"), name, hash);
        b.meta("zzz", name, MetaPatch { character: Some(who.into()), ..Default::default() });
    }
    library::scan(&b.db, "zzz").unwrap();
    for m in ["Shoes", "Boots"] { b.on("zzz", m, true); }
    let night = profiles::create(&b.db(), "zzz", "Night", Some(mine)).unwrap().id;
    (b, mine, night)
}
/// The mods a profile has on, by name.
fn on_in(pc: &Pc, id: i64) -> BTreeSet<String> {
    let on = profiles::members(&pc.db(), id).unwrap();
    pc.mods("zzz").into_iter().filter(|m| on.contains(&m.id)).map(|m| m.name).collect()
}
fn two(a: &Pc, files: &str) -> PathBuf { send(a, ExportRequest { mod_ids: vec![a.named("zzz", "Coca Cola").id, a.named("zzz", "Suit").id], ..whole("mods", files) }, "two") }

/// Into the profile in use: the mods are on as they were at the sender, only the skin they replace goes off, which the
/// window said before, and one Undo makes it all as it was.
#[test]
fn mods_put_in_the_profile_in_use() { in_time(|| {
    let (a, shelf) = pc_a();
    for (live, files) in [(true, "files"), (true, "links"), (false, "files"), (false, "links")] {
        let what = format!("live {live}, {files}");
        let (b, mine, _) = pc_c(live);
        let was = facts(&b, "zzz");
        let (p, opts) = (two(a, files), into("profile", Some(mine)));
        let said = goes_off(&b.db, &p, &opts).unwrap();
        // what a download changes isn't known yet
        assert_eq!((said.mods.into_iter().collect::<BTreeSet<_>>(), said.up_to), if files == "files" { (set(["Mine"]), false) } else { (set(["Mine", "Shoes"]), true) }, "{what}");
        let (r, notes) = open(&b, shelf, &p, &opts);
        assert_eq!((on_now(&b), on_in(&b, mine), notes), (set(["Coca Cola", "Shoes", "Boots"]), set(["Coca Cola", "Shoes", "Boots"]), vec![]), "{what}");
        assert_eq!((r.turned_off, r.offer, r.on, b.mods("zzz").len()), (if files == "files" { vec!["Mine".to_string()] } else { vec![] }, None, vec![], 5), "{what}");
        let cola = b.named("zzz", "Coca Cola").id;
        assert_eq!(library::saved_vars(&b.db(), "zzz", &cola).unwrap().iter().find(|v| v.var == "coat").map(|v| v.value.clone()), Some("2".into()), "{what}");
        undo(&b.db, &r.undo).unwrap();
        assert_eq!(differences(&was, &facts(&b, "zzz"), None), Vec::<String>::new(), "{what}");
    }
}) }

/// Into another profile: nothing that is on now changes, in the game or in the profile in use. The picked one has them,
/// as it would be with a switch to it.
#[test]
fn mods_put_in_another_profile() { in_time(|| {
    let (a, shelf) = pc_a();
    for (live, files) in [(true, "links"), (false, "files"), (false, "links")] {
        let what = format!("live {live}, {files}");
        let (b, mine, night) = pc_c(live);
        let was = facts(&b, "zzz");
        let (p, opts) = (two(a, files), into("profile", Some(night)));
        assert_eq!(goes_off(&b.db, &p, &opts).unwrap().up_to, files == "links");
        let (r, _) = open(&b, shelf, &p, &opts);
        assert_eq!((on_now(&b), on_in(&b, mine)), (set(["Mine", "Shoes", "Boots"]), set(["Mine", "Shoes", "Boots"])), "{what}");
        assert_eq!((on_in(&b, night), r.offer, r.profile_id), (set(["Coca Cola", "Shoes", "Boots"]), Some(night), None), "{what}");
        profiles::activate(&b.db(), night).unwrap();
        assert_eq!(on_now(&b), set(["Coca Cola", "Shoes", "Boots"]), "{what}");
        profiles::activate(&b.db(), mine).unwrap();
        undo(&b.db, &r.undo).unwrap();
        assert_eq!(differences(&was, &facts(&b, "zzz"), None), Vec::<String>::new(), "{what}");

        // with the switch it is in use at once, and one Undo goes back to the one before
        let (r, _) = open(&b, shelf, &p, &ImportOptions { switch: true, ..opts });
        assert_eq!((on_now(&b), r.profile_id), (set(["Coca Cola", "Shoes", "Boots"]), Some(night)), "{what}");
        undo(&b.db, &r.undo).unwrap();
        assert_eq!(differences(&was, &facts(&b, "zzz"), None), Vec::<String>::new(), "{what}");
    }
}) }

/// A new profile with the name the player gave it: the file's mods in it and nothing else, and nothing on now changes.
#[test]
fn mods_put_in_a_new_profile() { in_time(|| {
    let (a, shelf) = pc_a();
    for files in ["files", "links"] {
        let (b, mine, _) = pc_c(false);
        let was = facts(&b, "zzz");
        let p = two(a, files);
        let (r, _) = open(&b, shelf, &p, &into("new", None));
        let made = profiles::get(&b.db(), r.offer.unwrap()).unwrap();
        assert_eq!((made.name.as_str(), made.active, on_in(&b, made.id)), ("Party", false, set(["Coca Cola"])), "{files}");
        assert_eq!((on_now(&b), on_in(&b, mine)), (set(["Mine", "Shoes", "Boots"]), set(["Mine", "Shoes", "Boots"])), "{files}");
        // the same again makes no second one
        assert_eq!(open(&b, shelf, &p, &into("new", None)).0.profiles, Vec::<i64>::new());
        undo(&b.db, &r.undo).unwrap();
        assert_eq!(differences(&was, &facts(&b, "zzz"), None), Vec::<String>::new(), "{files}");
    }
}) }

/// Undo and the same file once more: what the sender had on is on, also what has to download, and the player's own profile keeps its name.
#[test]
fn a_file_undone_and_opened_again_comes_in_whole() { in_time(|| {
    let (a, shelf) = pc_a();
    let story = profiles::list(&a.db(), "zzz").unwrap().into_iter().find(|p| p.active).unwrap();
    let p = send(a, ExportRequest { profile_id: Some(story.id), ..whole("profile", "links") }, "again");
    for live in [true, false] {
        let what = format!("live {live}");
        let b = Pc::new("b", &["zzz"], live);
        let was = profiles::list(&b.db(), "zzz").unwrap();
        let (r, _) = open(&b, shelf, &p, &with_profiles());
        let (on, profiles_of) = (on_now(&b), |b: &Pc| profiles::list(&b.db(), "zzz").unwrap().into_iter().map(|p| (p.name, p.active)).collect::<Vec<_>>());
        let with = profiles_of(&b);
        assert!(on.contains("Coca Cola"), "{what}: {on:?}");
        undo(&b.db, &r.undo).unwrap();
        library::scan(&b.db, "zzz").unwrap();
        assert_eq!((b.mods("zzz").len(), profiles_of(&b)), (0, was.iter().map(|p| (p.name.clone(), p.active)).collect()), "{what}");
        open(&b, shelf, &p, &with_profiles());
        assert_eq!((on_now(&b), profiles_of(&b)), (on, with), "{what}, once more");
    }
}) }

/// The sender's profile is called "Default" too, as on every PC: Undo gives the player's own back under its name.
#[test]
fn undo_leaves_the_default_profile_its_name() { in_time(|| {
    let (a, b) = (Pc::new("a", &["zzz"], false), Pc::new("b", &["zzz"], false));
    own(&a, "zzz", "Ellen Joe/Mine", "Mine", "aa000001");
    a.on("zzz", "Mine", true);
    let names = |b: &Pc| profiles::list(&b.db(), "zzz").unwrap().into_iter().map(|p| (p.name, p.active)).collect::<Vec<_>>();
    let was = names(&b);
    let r = import(&b.db, &send(&a, whole("game", "files"), "default"), &with_profiles(), &|_, _| {}).unwrap();
    assert_eq!((names(&b), on_now(&b)), (was.clone(), set(["Mine"])), "it took the place of the empty one");
    undo(&b.db, &r.undo).unwrap();
    assert_eq!((names(&b), b.mods("zzz").len()), (was, 0));
}) }

/// A copy the import replaced is back after Undo, on as it was and with the player's own change in it.
#[test]
fn undo_brings_a_replaced_copy_back() { in_time(|| {
    let (a, shelf) = pc_a();
    for files in ["files", "links"] {
        let (b, mine, _) = pc_c(false);
        get(&b, shelf, "zzz", 101, "My Cola", "Ellen Joe", &[], false);
        b.on("zzz", "My Cola", true);
        fs::write(Path::new(&b.named("zzz", "My Cola").path).join("mine.txt"), "mine").unwrap();
        library::scan(&b.db, "zzz").unwrap();
        let was = facts(&b, "zzz");
        let (p, opts) = (two(a, files), ImportOptions { on_existing: "replace".into(), ..into("profile", Some(mine)) });
        // both skins were on already, so the new copy turns nothing off
        assert_eq!(goes_off(&b.db, &p, &opts).unwrap(), GoesOff::default());
        let (r, _) = open(&b, shelf, &p, &opts);
        assert!(on_now(&b).contains("Mine"), "{files}");
        assert!(on_now(&b).contains("Coca Cola") && !Path::new(&b.named("zzz", "Coca Cola").path).join("mine.txt").exists(), "{files}");
        undo(&b.db, &r.undo).unwrap();
        assert_eq!(differences(&was, &facts(&b, "zzz"), None), Vec::<String>::new(), "{files}");
    }
}) }

/// Two skins of one character the sender had on together stay on together, in whatever order they come. With "one skin
/// per character" off, the player's own stays too, and the window says nothing goes off.
#[test]
fn skins_sent_together_stay_together() { in_time(|| {
    let (_, shelf) = pc_a();
    let a = Pc::new("a2", &["zzz"], false);
    let ids: Vec<String> = [(101, "Coca Cola"), (103, "Bunny")].iter().map(|(f, n)| get(&a, shelf, "zzz", *f, n, "Ellen Joe", &[], false)).collect();
    for m in ["Coca Cola", "Bunny"] { a.on("zzz", m, true); }
    for files in ["links", "files"] {
        let p = send(&a, ExportRequest { mod_ids: ids.clone(), ..whole("mods", files) }, "both");
        for in_use in [true, false] {
            let (b, mine, night) = pc_c(false);
            let id = if in_use { mine } else { night };
            open(&b, shelf, &p, &into("profile", Some(id)));
            assert_eq!(on_in(&b, id), set(["Coca Cola", "Bunny", "Shoes", "Boots"]), "{files}, {in_use}");
        }
        let (b, mine, _) = pc_c(false);
        b.db().set_setting("zzz.oneSkin", "0").unwrap();
        assert_eq!(goes_off(&b.db, &p, &into("profile", Some(mine))).unwrap(), GoesOff::default());
        open(&b, shelf, &p, &into("profile", Some(mine)));
        assert_eq!(on_now(&b), set(["Coca Cola", "Bunny", "Mine", "Shoes", "Boots"]), "{files}");
    }
}) }

/// The picked profile is deleted while the downloads run: the mods come in off and nothing else changes. One deleted
/// before the import is said, and nothing comes in.
#[test]
fn a_picked_profile_that_is_gone() { in_time(|| {
    let (a, shelf) = pc_a();
    let p = two(a, "links");
    for in_use in [false, true] {
        let (b, mine, night) = pc_c(false);
        let id = if in_use { mine } else { night };
        let mut r = import(&b.db, &p, &into("profile", Some(id)), &|_, _| {}).unwrap();
        profiles::delete(&b.db(), id).unwrap();
        let mut reqs = std::mem::take(&mut r.downloads);
        resolve::apply(&mut reqs, &answers(shelf), &HashSet::new());
        for (i, q) in reqs.iter().enumerate() {
            let stage = b.data().join("staging").join(format!("dl-{i}"));
            unpack(shelf, q.file_id, &stage);
            assert_eq!(place(&b.db, &b.data(), "zzz", &stage, &q.meta, &[]).unwrap().notes, Vec::<String>::new());
        }
        assert_eq!((on_now(&b), b.mods("zzz").len()), (set(["Mine", "Shoes", "Boots"]), 5));
        let e = import(&b.db, &p, &into("profile", Some(id)), &|_, _| {}).unwrap_err();
        assert_eq!(e.to_string(), "That profile isn't there anymore");
        undo(&b.db, &r.undo).unwrap();
        assert_eq!(b.mods("zzz").len(), 3);
    }
}) }

/// Cancel: the profile has the mods that are in, and nothing of the ones that didn't come.
#[test]
fn a_stopped_import_leaves_only_what_came_in_the_profile() { in_time(|| {
    let (a, _) = pc_a();
    let p = send(a, whole("game", "unlinked"), "some");
    for in_use in [true, false] {
        let (b, mine, night) = pc_c(false);
        let id = if in_use { mine } else { night };
        let r = import(&b.db, &p, &into("profile", Some(id)), &|_, _| stop()).unwrap();
        assert!(r.stopped && r.downloads.is_empty(), "{:?}", r.notes);
        let here: BTreeSet<String> = b.mods("zzz").into_iter().map(|m| m.id).collect();
        assert!(profiles::snapshot(&b.db(), id).unwrap().mods.iter().all(|m| here.contains(&m.mod_id)));
        undo(&b.db, &r.undo).unwrap();
        assert_eq!((b.mods("zzz").len(), on_in(&b, id)), (3, set(["Mine", "Shoes", "Boots"])));
    }
}) }

/// The same file opened again while the downloads wait, with another profile picked: what was picked last counts.
#[test]
fn a_file_opened_again_goes_where_it_was_put_last() { in_time(|| {
    let (a, shelf) = pc_a();
    let (b, mine, _) = pc_c(false);
    let p = two(a, "links");
    let mut q = crate::queue::Queue::default();
    for opts in [into("none", None), into("profile", Some(mine))] {
        for x in import(&b.db, &p, &opts, &|_, _| {}).unwrap().downloads { q.add(x); }
    }
    assert_eq!(q.items.len(), 2);
    for i in &q.items {
        let stage = b.data().join("staging").join(format!("dl-{}", i.id));
        unpack(shelf, i.req.file_id, &stage);
        place(&b.db, &b.data(), "zzz", &stage, &i.req.meta, &[]).unwrap();
    }
    assert_eq!(on_now(&b), set(["Coca Cola", "Shoes", "Boots"]));
}) }

/// What the player wrote for themselves stays home when they say so, as does a mod left out by hand.
#[test]
fn notes_and_single_mods_can_stay_home() { in_time(|| {
    let (a, _) = pc_a();
    let out = a.named("zzz", "Red version").id;
    let req = ExportRequest { skip_notes: true, leave: vec![out.clone()], ..whole("game", "files") };
    let plan = plan(&a.db(), &req).unwrap();
    assert_eq!((plan.mods, plan.list.len(), plan.noted), (11, 12, 2));
    assert!(plan.links.contains("Coca Cola by Author: https://gamebanana.com/mods/1"), "{}", plan.links);
    let p = send(&a, req, "few");
    let mut z = open_zip(&p).unwrap();
    let mut text = String::new();
    for i in 0..z.len() { let mut f = z.by_index(i).unwrap(); if f.name().ends_with(".json") { f.read_to_string(&mut text).unwrap(); } }
    for secret in ["don't touch", "made by me", "summer", &out] { assert!(!text.contains(secret), "{secret}"); }
}) }

/// Cancel leaves no file, and never half a mod.
#[test]
fn stopping_leaves_nothing_half_done() { in_time(|| {
    let (a, _) = pc_a();
    let dest = a.root.join("stopped.gmod");
    let req = ExportRequest { dest: dest.to_string_lossy().into(), ..whole("all", "files") };
    let r = export(&a.db, &req, &|_, _| stop());
    assert!(matches!(r, Err(Error::Cancelled)), "{r:?}");
    let near: Vec<_> = fs::read_dir(&a.root).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.contains("stopped")).collect();
    assert!(near.is_empty(), "{near:?}");

    let p = send(&a, whole("game", "files"), "whole");
    let b = Pc::new("b", &["zzz"], false);
    let r = import(&b.db, &p, &with_profiles(), &|done, total| if done * 2 > total { stop() }).unwrap();
    assert!(r.stopped && r.profiles.is_empty() && r.notes.is_empty(), "{:?}", r.notes);
    assert!((1..12).contains(&r.added.len()), "{}", r.added.len());
    assert_eq!(b.mods("zzz").len(), r.added.len());
    for m in b.mods("zzz") { let sent = a.named("zzz", &m.name); assert_eq!(mod_files(Path::new(&m.path)).len(), mod_files(Path::new(&sent.path)).len(), "{}", m.name); }
    let left: Vec<_> = walkdir::WalkDir::new(b.data().join("staging")).into_iter().flatten().filter(|e| e.file_type().is_file()).collect();
    assert!(left.is_empty(), "{left:?}");
    // and the rest comes with the next go
    let r = import(&b.db, &p, &with_profiles(), &|_, _| {}).unwrap();
    assert_eq!((b.mods("zzz").len(), r.stopped), (12, false));
}) }

/// A file cut off or damaged on its way: whatever came out of it is whole, and the words say what to do.
#[test]
fn a_damaged_file_never_leaves_half_a_mod() { in_time(|| {
    let (a, _) = pc_a();
    let p = send(&a, whole("game", "files"), "whole");
    let good = fs::read(&p).unwrap();
    let b = Pc::new("b", &["zzz"], false);
    let bad = b.root.join("bad.gmod");
    for part in [1, 3, 50, 90, 99] {
        fs::write(&bad, &good[..good.len() * part / 100]).unwrap();
        let e = inspect(&b.db(), &bad).unwrap_err().to_string();
        assert_eq!(e, "This .gmod file isn't complete. Download it again, or ask for it again");
    }
    fs::write(&bad, b"hello").unwrap();
    assert_eq!(inspect(&b.db(), &bad).unwrap_err().to_string(), "This isn't a .gmod file");
    // one byte wrong inside a mod's file: that mod stays out, the others come
    let at = { let mut z = open_zip(&p).unwrap(); let f = z.by_name("mods/3/coat.dds").or(Err(())).map(|f| f.data_start()); f.unwrap_or_else(|_| panic!("no such file")) as usize };
    let mut hurt = good.clone();
    hurt[at + 2] ^= 0xff;
    fs::write(&bad, &hurt).unwrap();
    let r = import(&b.db, &bad, &Default::default(), &|_, _| {}).unwrap();
    assert_eq!((r.added.len(), r.notes.len(), b.mods("zzz").len()), (11, 1, 11), "{:?}", r.notes);
    assert!(r.notes[0].ends_with("the .gmod file is damaged. Ask for it again"), "{:?}", r.notes);
}) }

/// The game is open: the mods come in, and their options wait for it to close instead of getting lost.
#[test]
fn options_wait_for_the_game_to_close() { in_time(|| {
    let (a, shelf) = pc_a();
    let b = Pc::new("b", &["zzz"], false);
    let p = send(&a, ExportRequest { mod_ids: vec![a.named("zzz", "Coca Cola").id], ..whole("mods", "files") }, "one");
    crate::launch::TEST_RUNNING.with(|r| r.set(true));
    open(&b, &shelf, &p, &Default::default());
    b.on("zzz", "Coca Cola", true);
    assert!(!fs::read_to_string(b.root.join("zzz/d3dx_user.ini")).unwrap_or_default().contains("coat"));
    crate::launch::TEST_RUNNING.with(|r| r.set(false));
    library::game_closed(&b.db(), "zzz");
    assert!(fs::read_to_string(b.root.join("zzz/d3dx_user.ini")).unwrap().contains("coat = 2"));
}) }

/// A mod whose folder would make a path too long for the game's loader gets a shorter one.
#[test]
fn a_long_name_is_cut_to_what_the_loader_opens() { in_time(|| {
    let a = Pc::new("o", &["zzz"], false);
    let name = "a very long name ".repeat(9);
    own(&a, "zzz", &format!("Ellen Joe/{}", name.trim()), "Long", "aa000001");
    let b = Pc::new(&"b".repeat(60), &["zzz"], false);
    let p = send(&a, ExportRequest { mod_ids: vec![a.named("zzz", "Long").id], ..whole("mods", "files") }, "long");
    open(&b, &Shelf::new(), &p, &Default::default());
    let m = b.named("zzz", "Long");
    for (f, ..) in mod_files(Path::new(&m.path)) { assert!(f.to_string_lossy().encode_utf16().count() < 260, "{}", f.display()); }
}) }

/// Another manager left a folder around the mod's files on the sender's PC, which a download doesn't have: options, keys
/// and what the profiles keep of them find the ini anyway.
#[test]
fn options_find_their_ini_in_a_fresh_download() { in_time(|| {
    let (a, mut shelf) = (Pc::new("o", &["zzz"], false), Shelf::new());
    shelf.insert(101, Page { mod_id: 1, name: "coca.zip".into(), files: plain("", "aa000001") });
    own(&a, "zzz", "Ellen Joe/Coca/coca_0fdea", "x", "aa000001");
    fs::remove_file(a.root.join("zzz/Mods/Ellen Joe/Coca/coca_0fdea").join(SIDECAR_FILE)).unwrap();
    let dir = a.root.join("zzz/Mods/Ellen Joe/Coca");
    a.db().conn.execute("DELETE FROM mods", []).unwrap();
    library::add_folder(&a.db(), "zzz", &dir, Some(Sidecar { format: 1, name: "Coca Cola".into(), source: Some(source(&shelf, 101)), ..Default::default() })).unwrap();
    pick(&a, "zzz", "Coca Cola", "coat", "2");
    let m = a.named("zzz", "Coca Cola");
    let ini = ini::mod_inis(Path::new(&m.path)).remove(0).1;
    crate::keys::rebind(&a.db(), "zzz", &m.id, &crate::keys::KeyTarget { ini, section: "KeyCoat".into(), field: "key".into(), index: 0 }, "VK_F6").unwrap();
    profiles::create(&a.db(), "zzz", "Other", None).unwrap();
    let p = send(&a, whole("game", "links"), "folder");
    let b = Pc::new("b", &["zzz"], false);
    let (_, said) = open(&b, &shelf, &p, &with_profiles());
    assert!(said.is_empty(), "{said:?}");
    let got = b.named("zzz", "Coca Cola");
    let vars: Vec<String> = library::saved_vars(&b.db(), "zzz", &got.id).unwrap().into_iter().map(|v| format!("{}:{}={}", v.ini, v.var, v.value)).collect();
    assert_eq!(vars, ["mod.ini:coat=2"]);
    assert!(fs::read_to_string(Path::new(&got.path).join("mod.ini")).unwrap().contains("key = VK_F6"));
    let other = profiles::list(&b.db(), "zzz").unwrap().into_iter().find(|p| p.name == "Other").unwrap().id;
    assert_eq!(profiles::snapshot(&b.db(), other).unwrap().vars.into_iter().map(|v| v.ini).collect::<Vec<_>>(), ["mod.ini"]);
}) }

/// The page's password goes with the download, as when it is fetched from its page.
#[test]
fn a_download_brings_the_pages_password() { in_time(|| {
    let json = r#"[{"_idRow":1,"_sText":"Unzip it.<br><b>Password: coat1<\/b>","_aFiles":[{"_idRow":10,"_sFile":"a.zip","_sDescription":"密码：saye"}]}]"#;
    let info: HashMap<u64, resolve::RemoteMod> = resolve::parse_multi(json).unwrap().into_iter().map(|m| (m.id, m)).collect();
    let mut reqs = vec![QueueRequest { game: "zzz".into(), gb_mod_id: 1, file_id: 10, ..Default::default() }];
    assert!(resolve::apply(&mut reqs, &info, &HashSet::new()).is_empty());
    assert_eq!(reqs[0].meta.passwords, ["saye", "coat1"]);
    // the pages gamebanana.test.ts reads
    for (page, want) in [("<b>Unzip the password：saye</b><br>more", &["saye"][..]), ("Creating mods.password is saye.<br>解压密码saye", &["saye"]), ("password=fooyet666", &["fooyet666"]),
        ("解压密码：怮情", &["怮情"]), ("Password: fEFmZF0", &["fEFmZF0"]), ("去除了压缩包的密码", &[]), ("A coat for her", &[])] {
        assert_eq!(resolve::passwords_in(page), want, "{page}");
    }
}) }

/// A file in the way of the new one, held open by another program: it stays, and no leftover does.
#[cfg(windows)]
#[test]
fn a_file_in_use_is_left_alone() { in_time(|| {
    use std::os::windows::fs::OpenOptionsExt;
    let (a, _) = pc_a();
    let dest = a.root.join("busy.gmod");
    fs::write(&dest, "the old one").unwrap();
    let held = fs::OpenOptions::new().read(true).share_mode(1).open(&dest).unwrap();
    let e = export(&a.db, &ExportRequest { dest: dest.to_string_lossy().into(), ..whole("game", "links") }, &|_, _| {}).unwrap_err();
    assert_eq!(e.to_string(), "Windows wouldn't let gachamod change \"busy.gmod\". Close the game or any program using it, then try again");
    drop(held);
    assert_eq!(fs::read_to_string(&dest).unwrap(), "the old one");
    assert!(!a.root.join("busy.gmod.part").exists());
}) }

/// Files from before this version still have the lines that let a mod switch in game on the PC they came from.
#[test]
fn an_older_file_loses_its_gates() { in_time(|| {
    let (a, _) = pc_a();
    let gated = fs::read(ini::mod_inis(Path::new(&a.named("zzz", "Red version").path)).remove(0).0).unwrap();
    assert!(crate::live::plain(&gated).is_some(), "PC A switches it in game");
    let b = Pc::new("b", &["zzz"], false);
    let p = b.root.join("old.gachamod");
    let mut z = zip::ZipWriter::new(File::create(&p).unwrap());
    let o = zip::write::SimpleFileOptions::default();
    let m = Manifest { format: 1, game: "zzz".into(), kind: "mods".into(), mods: vec![PackedMod { dir: "mods/0".into(), rel_path: "Red".into(), enabled: true, sidecar: Sidecar { name: "Red".into(), ..Default::default() }, ..Default::default() }], ..Default::default() };
    z.start_file(MANIFEST, o).unwrap();
    z.write_all(serde_json::to_string(&m).unwrap().as_bytes()).unwrap();
    z.start_file("mods/0/mod.ini", o).unwrap();
    z.write_all(&gated).unwrap();
    z.finish().unwrap();
    import(&b.db, &p, &Default::default(), &|_, _| {}).unwrap();
    assert_eq!(fs::read(b.root.join("zzz/Mods/DISABLED Red/mod.ini")).unwrap(), crate::live::plain(&gated).unwrap());
}) }

/// A thousand mods, and a mod bigger than a zip without zip64 holds. `--ignored`: it writes 9 GB.
#[test]
#[ignore]
fn big_ones() {
    let a = Pc::new("o", &["zzz"], false);
    for i in 0..1000 { own(&a, "zzz", &format!("Many/Mod {i}"), &format!("Mod {i}"), &format!("{i:08x}")); }
    let time = |what: &str, at: std::time::Instant| println!("{what}: {:?}", at.elapsed());
    let at = std::time::Instant::now();
    plan(&a.db(), &whole("game", "files")).unwrap();
    time("plan", at);
    let at = std::time::Instant::now();
    let p = send(&a, whole("game", "files"), "thousand");
    time("export", at);
    let b = Pc::new("b", &["zzz"], false);
    let at = std::time::Instant::now();
    inspect(&b.db(), &p).unwrap();
    time("open", at);
    let at = std::time::Instant::now();
    let r = import(&b.db, &p, &with_profiles(), &|_, _| {}).unwrap();
    time("import", at);
    assert_eq!((r.added.len(), r.notes.len()), (1000, 0));
    let at = std::time::Instant::now();
    let r = import(&b.db, &p, &with_profiles(), &|_, _| {}).unwrap();
    time("import again", at);
    assert_eq!((r.added.len(), r.skipped, r.profiles.len()), (0, 1000, 0));

    let c = Pc::new("c", &["zzz"], false);
    own(&c, "zzz", "Big", "Big", "aa000001");
    let big = 4_400_000_000u64;
    File::create(c.root.join("zzz/Mods/Big/big.dds")).unwrap().set_len(big).unwrap();
    let at = std::time::Instant::now();
    let p = send(&c, ExportRequest { mod_ids: vec![c.named("zzz", "Big").id], ..whole("mods", "files") }, "big");
    time("export of 4.4 GB", at);
    let b = Pc::new("d", &["zzz"], false);
    let at = std::time::Instant::now();
    let r = import(&b.db, &p, &Default::default(), &|_, _| {}).unwrap();
    time("import of 4.4 GB", at);
    assert!(r.notes.is_empty(), "{:?}", r.notes);
    assert_eq!(fs::metadata(Path::new(&b.named("zzz", "Big").path).join("big.dds")).unwrap().len(), big);
}

/// A copy of a real library, sent to an empty PC in each way. What an archive on GameBanana holds is made from the mod
/// here: without gachamod's lines, and with every part on.
#[test]
#[ignore]
fn a_real_library() {
    let Some(root) = std::env::var_os("GACHAMOD_REAL").map(PathBuf::from) else { return };
    crate::live::draw_later();
    let db: Shared = Arc::new(Mutex::new(Db::open(&root.join("data").join("gachamod.sqlite")).unwrap()));
    assert!(crate::games::mods_dir(&lock(&db), "zzz").unwrap().starts_with(&root), "the database points outside the copy");
    // the folder is the caller's: Pc would remove it
    let a = std::mem::ManuallyDrop::new(Pc { root: root.clone(), db });
    library::scan(&a.db, "zzz").unwrap();
    let mut shelf = Shelf::new();
    for (i, m) in a.mods("zzz").into_iter().enumerate().filter(|(_, m)| linked(m)) {
        let src = m.source.clone().unwrap();
        let off: Vec<(String, String)> = library::parts_in(Path::new(&m.path)).into_iter().filter(|p| !p.enabled).map(|p| { let on = clean_rel(&p.folder); (format!("{}/", p.folder), format!("{on}/")) }).collect();
        let files = mod_files(Path::new(&m.path)).into_iter().map(|(abs, rel, _)| {
            let bytes = fs::read(&abs).unwrap();
            let rel = off.iter().find_map(|(from, to)| rel.strip_prefix(from.as_str()).map(|r| format!("{to}{r}"))).unwrap_or(rel);
            (rel, crate::live::plain(&bytes).unwrap_or(bytes))
        }).collect();
        shelf.entry(src.file_id.unwrap_or(9_000_000 + i as u64)).or_insert(Page { mod_id: src.mod_id, name: src.file_name.unwrap_or_default(), files });
    }
    let before = facts(&a, "zzz");
    // one way at a time when asked: GM_WAY=links
    let way = std::env::var("GM_WAY").unwrap_or_default();
    for live in [false, true] {
        for files in ["links", "unlinked", "files"].into_iter().filter(|f| way.is_empty() || way == *f) {
            let b = Pc::new("real", &["zzz"], live);
            let at = std::time::Instant::now();
            let p = send(&a, whole("game", files), &format!("real-{files}"));
            let (sent, at) = (at.elapsed(), std::time::Instant::now());
            let (r, said) = open(&b, &shelf, &p, &with_profiles());
            println!("\n=== {files} / live on B: {live}: {} KB in {sent:?}, opened in {:?}: added {}, queued {}, missing {}, profiles {}", fs::metadata(&p).unwrap().len() / 1024, at.elapsed(), r.added.len(), r.queued, r.missing.len(), r.profiles.len());
            for s in said { println!("  said: {}", s.chars().take(300).collect::<String>()); }
            let mut kinds: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for d in differences(&before, &facts(&b, "zzz"), None) {
                let kind = if d.contains(": file ") { "a file".into() } else { d.split(": ").nth(1).unwrap_or("").to_string() };
                kinds.entry(kind).or_default().push(d);
            }
            for (k, v) in kinds { println!("  {k}: {}\n    {}", v.len(), v.iter().take(4).cloned().collect::<Vec<_>>().join("\n    ")); }
        }
    }
}
