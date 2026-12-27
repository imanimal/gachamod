//! Mods for other places than Mods through the real install, on and off, updated, removed, in folders laid out like the games'
//! own. The sound packages are built like the real ones of Zenless Zone Zero 3.4, the lists in `.zzar` files like the three
//! versions found on GameBanana.
use super::*;
use crate::db::Shared;
use crate::games::GamePaths;
use crate::install::{self, InstallMeta, InstallOutcome, NextStep};
use crate::launch::TEST_RUNNING;
use crate::library;
use crate::model::ModSource;
use std::fs;
use std::io::Write as _;
use std::sync::Arc;

struct World { _dir: tempfile::TempDir, db: Shared, game: &'static str, root: PathBuf, mods: PathBuf, data: PathBuf }

impl World {
    fn new(game: &'static str) -> World {
        let dir = tempfile::tempdir().unwrap();
        let top = fs::canonicalize(dir.path()).unwrap();
        let top = PathBuf::from(top.to_string_lossy().trim_start_matches(r"\\?\"));
        let (data, loader) = (top.join("data"), top.join("loader"));
        let w = World { root: top.join("game"), mods: loader.join("Mods"), data: data.clone(), game, db: Arc::new(Mutex::new(Db::open(&data.join("gachamod.sqlite")).unwrap())), _dir: dir };
        fs::create_dir_all(&w.mods).unwrap();
        fs::write(loader.join("d3dx.ini"), "[Loader]\n").unwrap();
        let exe = match game { "ef" => "Endfield.exe", "ww" => "Wuthering Waves.exe", "zzz" => "ZenlessZoneZero.exe", "hsr" => "StarRail.exe", "p5x" => "client/pc/P5X.exe", _ => unreachable!() };
        w.game_file(exe, "x");
        let own = if game == "p5x" { w.root.join("client/pc") } else { w.root.clone() };
        let text = |p: &Path| Some(p.to_string_lossy().into_owned());
        crate::games::save_paths(&w.db.lock().unwrap(), game, &GamePaths { game_dir: text(&own), importer_dir: text(&loader), mods_dir: text(&w.mods), ..Default::default() }).unwrap();
        w
    }
    fn game_file(&self, rel: &str, b: impl AsRef<[u8]>) { let p = at(&self.root, rel); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, b).unwrap(); }
    fn there(&self, rel: &str) -> Option<String> { fs::read(at(&self.root, rel)).ok().map(|b| String::from_utf8_lossy(&b).into_owned()) }
    /// The game's folder: every file in it with what it says.
    fn whole(&self) -> Vec<(String, Vec<u8>)> { files_in(&self.root).iter().map(|f| (rel_of(&self.root, f), fs::read(f).unwrap())).collect() }
    fn meta(name: &str, id: u64) -> InstallMeta { InstallMeta { name: Some(name.into()), source: Some(ModSource { site: "gamebanana".into(), mod_id: id, ..Default::default() }), ..Default::default() } }
    fn put(&self, meta: &InstallMeta, files: &[(&str, &[u8])], pick: Option<usize>) -> InstallOutcome {
        let zip = self.data.join("a.zip");
        let mut z = zip::ZipWriter::new(fs::File::create(&zip).unwrap());
        for (n, b) in files { z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap(); z.write_all(b).unwrap(); }
        z.finish().unwrap();
        let s = install::stage_any(&self.data, &zip).unwrap();
        let o = install::place_all(&self.db, &self.data, self.game, &s, meta).unwrap();
        match (o.needs_choice, pick) {
            (Some(c), Some(i)) => { assert!(o.looks); install::place(&self.db, &self.data, self.game, &s, meta, &[c[i].key.clone()]).unwrap() }
            (c, _) => InstallOutcome { needs_choice: c, installed: o.installed, notes: o.notes, elsewhere: o.elsewhere, next: o.next, ..Default::default() },
        }
    }
    fn set(&self, id: &str, on: bool) { library::set_enabled_with(&self.db.lock().unwrap(), self.game, &[id.to_string()], on, Some(false)).unwrap(); }
    fn sync(&self) -> Synced { super::sync(&self.db, self.game, true).unwrap() }
    fn home(&self, id: &str) -> PathBuf { PathBuf::from(library::get(&self.db.lock().unwrap(), self.game, id).unwrap().path) }
    fn list(&self) -> Option<List> { out::read(&list_of(&self.data, self.game)) }
}

const EFF_INI: &[u8] = b"[Mod]\nformat=3\nid=coat\nkey_switch_enabled=1\n[TextureA]\ndds=textures/a.dds\n";

/// A mod for Endfield Framework: the loader reads nothing of it, it lies in EFF's folder while it is on, and what the player switched
/// in the game is there again the next time.
#[test]
fn a_mod_for_endfield_framework() {
    let w = World::new("ef");
    let files: &[(&str, &[u8])] = &[("Red Coat/mod.ini", EFF_INI), ("Red Coat/textures/a.dds", b"red"), ("Red Coat/materials/M_a.effres", b"m"), ("Red Coat/tool.exe", b"x"), ("Red Coat/hidden.dds", b"MZ")];
    let o = w.put(&World::meta("Red Coat", 1), files, None);
    assert!(o.elsewhere.is_none() && matches!(&o.next, Some(NextStep::Open { url, .. }) if url == EFF_PAGE), "{o:?}");
    let id = o.installed[0].id.clone();
    assert_eq!((o.installed[0].goes, o.installed[0].ini_count), (Some(Goes::Eff), 0));
    w.set(&id, true);
    let before = w.whole();
    assert_eq!((w.sync(), w.whole() == before), (Synced::default(), true), "without EFF nothing goes there");
    w.game_file("plugin/eff.dll", "x");
    w.game_file("plugin/mods/readme.txt", "theirs");
    let before = w.whole();
    assert!(w.sync().changed);
    assert_eq!(w.there("plugin/mods/Red Coat/mod.ini").unwrap().as_bytes(), EFF_INI);
    assert_eq!(w.there("plugin/mods/Red Coat/textures/a.dds").unwrap(), "red");
    assert!(w.there("plugin/mods/Red Coat/tool.exe").is_none() && w.there("plugin/mods/Red Coat/hidden.dds").is_none(), "no program goes along");
    assert_eq!(w.sync(), Synced::default(), "twice changes nothing");
    assert!(walkdir::WalkDir::new(&w.mods).into_iter().flatten().all(|e| !library::is_ini(&e.file_name().to_string_lossy())), "the game's own loader reads none of it");

    // the player switched something in the game, and EFF wrote it down
    w.game_file("plugin/mods/Red Coat/state.ini", "[Values]\n$shape=2\n");
    w.game_file("plugin/mods/Red Coat/mod.ini", String::from_utf8_lossy(EFF_INI).replace("enabled=1", "enabled=0"));
    w.set(&id, false);
    w.sync();
    assert_eq!(w.whole(), before);
    w.set(&id, true);
    w.sync();
    assert_eq!(w.there("plugin/mods/Red Coat/state.ini").as_deref(), Some("[Values]\n$shape=2\n"));
    assert!(w.there("plugin/mods/Red Coat/mod.ini").unwrap().contains("enabled=0"));

    // an update takes its place, removing it leaves the game as it was
    let o = w.put(&InstallMeta { replaces: Some(id.clone()), ..World::meta("Red Coat", 1) }, &[("Red Coat/mod.ini", EFF_INI), ("Red Coat/textures/a.dds", b"darker")], None);
    assert_eq!((o.installed[0].id.as_str(), o.installed[0].enabled), (id.as_str(), true));
    w.sync();
    assert_eq!(w.there("plugin/mods/Red Coat/textures/a.dds").as_deref(), Some("darker"));
    assert_eq!(w.there("plugin/mods/Red Coat/state.ini").as_deref(), Some("[Values]\n$shape=2\n"), "an update leaves the player's choices");
    library::remove(&w.db.lock().unwrap(), &w.data, "ef", std::slice::from_ref(&id), "removed").unwrap();
    w.sync();
    assert_eq!((w.whole(), w.list()), (before, None));
}

/// Mods that somebody put into EFF's folder are found, stay as they are, and come into the library when asked.
#[test]
fn one_put_there_by_hand() {
    let w = World::new("ef");
    w.game_file("plugin/eff.dll", "x");
    for (f, b) in [("mod.ini", EFF_INI), ("textures/a.dds", b"theirs"), ("state.ini", b"[Values]\n$a=1\n")] { w.game_file(&format!("plugin/mods/Red Coat/{f}"), b); }
    let before = w.whole();
    let id = w.put(&World::meta("Red Coat", 1), &[("Red Coat/mod.ini", EFF_INI), ("Red Coat/textures/a.dds", b"red")], None).installed[0].id.clone();
    w.set(&id, true);
    let s = w.sync();
    assert_eq!((w.whole() == before, s.notes.as_slice()), (true, ["gachamod didn't put Red Coat in the game's folder, so nothing there changes and the mod stays out".to_string()].as_slice()));
    library::remove(&w.db.lock().unwrap(), &w.data, "ef", &[id], "removed").unwrap();
    w.sync();
    assert_eq!(w.whole(), before);

    let found = by_hand(&w.db.lock().unwrap(), "ef");
    assert_eq!(found.iter().map(|b| (b.name.as_str(), b.goes)).collect::<Vec<_>>(), [("Red Coat", Goes::Eff)]);
    let m = take_in(&w.db, &w.data, "ef", &found[0].path).unwrap();
    assert!(m.enabled && by_hand(&w.db.lock().unwrap(), "ef").is_empty());
    w.sync();
    assert_eq!(w.whole(), before, "taken in, and still there");
    w.set(&m.id, false);
    w.sync();
    assert!(w.there("plugin/mods/Red Coat/mod.ini").is_none() && w.home(&m.id).join("eff/Red Coat/state.ini.gachamod").is_file());
}

const ENGINE: &str = "Client/Saved/Config/WindowsNoEditor/Engine.ini";

/// Settings go into the player's own file and out again, whatever the game wrote into it meanwhile.
#[test]
fn settings_of_the_game() {
    let w = World::new("ww");
    let own = "[Core.System]\r\nPaths=../../../Engine/Content\r\n\r\n[SystemSettings]\r\nr.Mine=1\r\nr.Fog=1\r\n";
    w.game_file(ENGINE, own);
    let mine = b"[Core.System]\nPaths=../../../Old/Content\n[SystemSettings]\nr.Fog=0\nr.Shadow=0\n";
    let o = w.put(&World::meta("Faster", 1), &[("Faster/DATA/Engine.ini", mine), ("Faster/DATA/desktop.ini", b"[ViewState]\nMode=\n"), ("Faster/Install.bat", b"x"), ("Faster/Delete.lnk", b"x")], None);
    assert_eq!((o.installed[0].goes, &o.elsewhere), (Some(Goes::Settings), &None));
    w.set(&o.installed[0].id, true);
    w.sync();
    let text = w.there(ENGINE).unwrap();
    assert!(text.contains("r.Fog=0\r\nr.Shadow=0") && text.contains("r.Mine=1") && !text.contains("Old/Content"), "{text}");
    // two mods for the same setting take turns, like two skins
    let other = w.put(&World::meta("Sharper", 2), &[("DeviceProfiles.ini", b"[Windows_High DeviceProfile]\nCVars=r.Pool=0\nCVars=r.Boost=20\n")], None);
    w.set(&other.installed[0].id, true);
    w.sync();
    assert_eq!(w.there("Client/Saved/Config/WindowsNoEditor/DeviceProfiles.ini").as_deref(), Some("[Windows_High DeviceProfile]\r\nCVars=r.Pool=0\r\nCVars=r.Boost=20\r\n"));
    // XXMI wrote a line of its own
    w.game_file(ENGINE, text.replace("r.Mine=1", "r.Mine=1\r\nr.Xxmi=1"));
    for m in [&o, &other] { w.set(&m.installed[0].id, false); }
    w.sync();
    assert_eq!(w.there(ENGINE).unwrap(), own.replace("r.Mine=1", "r.Mine=1\r\nr.Xxmi=1"));
    assert!(w.there("Client/Saved/Config/WindowsNoEditor/DeviceProfiles.ini").is_none() && w.list().is_none());
}

// ── sounds ──

fn wem(n: u8, len: usize) -> Vec<u8> { let mut b = b"RIFF".to_vec(); b.resize(len.max(8), n); b }
fn bank(wems: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let (mut didx, mut data) = (Vec::new(), Vec::new());
    for (id, b) in wems { data.resize(data.len().next_multiple_of(16), 0); for n in [*id, data.len() as u32, b.len() as u32] { didx.extend(n.to_le_bytes()); } data.extend(b); }
    [(b"BKHD", vec![7u8; 24]), (b"DIDX", didx), (b"DATA", data), (b"HIRC", vec![1, 0, 0, 0])].into_iter().flat_map(|(t, b)| [t.to_vec(), (b.len() as u32).to_le_bytes().to_vec(), b].concat()).collect()
}
/// A package as the game's: a list of languages, then its banks, streams and streams with long ids.
fn pck(banks: &[(u32, Vec<u8>)], streams: &[(u32, Vec<u8>)], long: &[(u64, Vec<u8>)]) -> Vec<u8> {
    let lang: Vec<u8> = [1u32, 12, 0].iter().flat_map(|n| n.to_le_bytes()).chain("sfx\0".encode_utf16().flat_map(u16::to_le_bytes)).collect();
    let sizes = [lang.len(), 4 + banks.len() * 20, 4 + streams.len() * 20, 4 + long.len() * 24];
    let head = 20 + sizes.iter().sum::<usize>();
    let mut at = (8 + head).div_ceil(16);
    let (mut out, mut body) = (b"AKPK".to_vec(), Vec::new());
    for n in [head, 1].into_iter().chain(sizes) { out.extend((n as u32).to_le_bytes()); }
    out.extend(lang);
    let mut table = |l: Vec<(Vec<u8>, &Vec<u8>)>, out: &mut Vec<u8>| {
        out.extend((l.len() as u32).to_le_bytes());
        for (id, b) in l {
            out.extend(id);
            for n in [16, b.len() as u32, at as u32, 0] { out.extend(n.to_le_bytes()); }
            body.extend(b);
            body.resize(body.len().next_multiple_of(16), 0);
            at += b.len().div_ceil(16);
        }
    };
    table(banks.iter().map(|(i, b)| (i.to_le_bytes().to_vec(), b)).collect(), &mut out);
    table(streams.iter().map(|(i, b)| (i.to_le_bytes().to_vec(), b)).collect(), &mut out);
    table(long.iter().map(|(i, b)| (i.to_le_bytes().to_vec(), b)).collect(), &mut out);
    out.resize(out.len().next_multiple_of(16), 0);
    out.extend(body);
    out
}
const SFX: &str = "ZenlessZoneZero_Data/StreamingAssets/Audio/Windows/Full/SoundBank_SFX_1.pck";
const NEW_SFX: &str = "ZenlessZoneZero_Data/Persistent/Audio/Windows/Full/SoundBank_SFX_1.pck";
/// The package of a game version: `newer` sounds came later. `song` and `hit` are what a mod changes.
fn package(song: Vec<u8>, hit: Vec<u8>, newer: bool) -> Vec<u8> {
    let mut banks = vec![(428, bank(&[(10, song), (11, wem(2, 33))])), (77, bank(&[(78, wem(3, 20))]))];
    if newer { banks.push((99, bank(&[(100, wem(9, 64))]))); }
    pck(&banks, &[(501, hit), (502, wem(5, 70))], &[(0x0125_013a_2a60_4c32, wem(6, 21))])
}
fn sounds_in(b: &[u8]) -> Vec<(u32, u8, usize)> {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("x.pck");
    fs::write(&f, b).unwrap();
    sounds::tests::all(&f).into_iter().map(|(id, b)| (id, *b.last().unwrap(), b.len())).collect()
}

/// A whole package from an older version of the game: only what the mod changed goes in, so the sounds that came since still play.
/// Two mods go in together, and an update of the game gets the same sounds again.
#[test]
fn sounds_of_the_game() {
    let w = World::new("zzz");
    w.game_file(SFX, package(wem(1, 40), wem(4, 50), true));
    let before = w.whole();
    let old = package(wem(200, 90), wem(4, 50), false);
    let song = w.put(&World::meta("New Song", 1), &[("New Song/SoundBank_SFX_1.pck", &old), ("New Song/readme.txt", b"put it in Persistent")], None);
    assert_eq!((song.installed[0].goes, song.notes.as_slice()), (Some(Goes::Sounds), ["1 sound goes into the game at the next start".to_string()].as_slice()));
    assert!(library::get(&w.db.lock().unwrap(), "zzz", &song.installed[0].id).unwrap().size_bytes < 2000, "not the whole package");
    // the sounds by themselves, in folders named after their place
    let hit = w.put(&World::meta("Bonk", 2), &[("SoundBank_SFX_1/direct/501.wem", &wem(201, 10))], None);
    for m in [&song, &hit] { w.set(&m.installed[0].id, true); }
    assert!(w.sync().changed);
    let now = fs::read(at(&w.root, NEW_SFX)).unwrap();
    assert_eq!(sounds_in(&now), [(10, 200, 90), (11, 2, 33), (78, 3, 20), (100, 9, 64), (501, 201, 10), (502, 5, 70), (0x2a60_4c32, 6, 21)]);
    assert!(fs::metadata(at(&w.root, NEW_SFX)).unwrap().permissions().readonly() && w.there(SFX).is_some());
    assert_eq!(w.sync(), Synced::default());

    // the game was updated: its package has another sound, and the mods' are in it again
    w.game_file(SFX, package(wem(1, 40), wem(44, 60), true));
    assert!(w.sync().changed);
    w.set(&hit.installed[0].id, false);
    w.sync();
    assert_eq!(sounds_in(&fs::read(at(&w.root, NEW_SFX)).unwrap())[4], (501, 44, 60));

    // while the game runs its folder stays as it is
    TEST_RUNNING.with(|r| r.set(true));
    let off = library::set_enabled(&w.db.lock().unwrap(), "zzz", &[song.installed[0].id.clone()], false).unwrap();
    assert_eq!(off.notes, ["The change shows at the game's next start"]);
    let s = w.sync();
    assert!(s.waits && w.there(NEW_SFX).is_some());
    TEST_RUNNING.with(|r| r.set(false));
    w.sync();
    w.game_file(SFX, package(wem(1, 40), wem(4, 50), true));
    assert_eq!((w.whole(), w.list()), (before, None), "and the folders made for it are gone");
}

/// The three versions of `.zzar` lists, and several versions of a song in one download.
#[test]
fn sounds_in_other_wrappings() {
    let w = World::new("zzz");
    w.game_file(SFX, package(wem(1, 40), wem(4, 50), true));
    let zzar = |list: &str| -> Vec<u8> {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (n, b) in [("metadata.json", format!("{{\"name\":\"a\",\"author\":\"b\",\"version\":\"1\",{list}}}").into_bytes()), ("wem_files/10.wem", wem(120, 30))] { z.start_file(n, zip::write::SimpleFileOptions::default()).unwrap(); z.write_all(&b).unwrap(); }
        z.finish().unwrap().into_inner()
    };
    let lists = [
        r#""format_version":"1.0","replacements":{"SoundBank_SFX_1.pck":{"10":{"wem_file":"wem_files/10.wem","bnk_id":428,"file_type":"bnk"}}}"#,
        r#""format_version":"2.0","replacements":{"SoundBank_SFX_1.pck":{"428.bnk":{"10":{"wem_file":"wem_files/10.wem"}}}}"#,
        r#""format_version":"3.0","replacements":{"Full/SoundBank_SFX_1.pck":{"428.bnk":{"10":{"wem_file":"wem_files/10.wem"}}}}"#,
    ];
    for (i, l) in lists.iter().enumerate() {
        let o = w.put(&World::meta("Song", 10 + i as u64), &[("Song.zzar", &zzar(l))], None);
        assert!(w.home(&o.installed[0].id).join("sounds/Audio/Windows/Full/SoundBank_SFX_1.pck/428/10.wem").is_file(), "{l}: {o:?}");
    }
    // dropped by itself, without an archive around it
    let f = w.data.join("Alone.zzar");
    fs::write(&f, zzar(lists[2])).unwrap();
    let s = install::stage_any(&w.data, &f).unwrap();
    assert_eq!(install::place(&w.db, &w.data, "zzz", &s, &World::meta("Alone", 20), &[]).unwrap().installed[0].goes, Some(Goes::Sounds));
    // three songs for one place: the player picks
    let files: Vec<(String, Vec<u8>)> = [("Meltdown", 1u8), ("Hibikase", 2), ("World", 3)].iter().map(|(n, k)| (format!("{n}/SoundBank_SFX_1.pck"), package(wem(100 + k, 50), wem(4, 50), false))).collect();
    let files: Vec<(&str, &[u8])> = files.iter().map(|(n, b)| (n.as_str(), b.as_slice())).collect();
    let asked = w.put(&World::meta("Songs", 30), &files, None).needs_choice.unwrap();
    assert_eq!(asked.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(), ["Hibikase", "Meltdown", "World"]);
    let o = w.put(&World::meta("Songs", 30), &files, Some(1));
    assert_eq!(*fs::read(w.home(&o.installed[0].id).join("sounds/Audio/Windows/Full/SoundBank_SFX_1.pck/428/10.wem")).unwrap().last().unwrap(), 101);
    // sounds the game doesn't have, and a file that isn't one
    let o = w.put(&World::meta("Old Song", 31), &[("SoundBank_SFX_40.pck", &package(wem(9, 9), wem(4, 50), false))], None);
    assert!(o.elsewhere.unwrap().starts_with("The game doesn't have the sounds"));
    let o = w.put(&World::meta("Text", 32), &[("SoundBank_SFX_1/428_bnk/10.wem", b"just a text")], None);
    w.set(&o.installed[0].id, true);
    assert_eq!(w.sync().notes, ["None of the sounds for SoundBank_SFX_1.pck are in the game anymore"]);
    assert!(w.there(NEW_SFX).is_none());
}

/// A package put there by hand or by another app stays, and can come into the library. The game's own hotfixes aren't one.
#[test]
fn a_sound_package_put_there_by_hand() {
    let w = World::new("zzz");
    let long = |song: u8| package(wem(song, 5000), wem(4, 50), true);
    w.game_file(SFX, long(1));
    w.game_file(NEW_SFX, long(222));
    w.game_file("ZenlessZoneZero_Data/Persistent/audio_version_persist", r#"{"files":[{"remoteName":"Audio/Windows/Full/Hotfix.pck"}]}"#);
    let theirs = w.there(NEW_SFX);
    let mine = w.put(&World::meta("Bonk", 2), &[("SoundBank_SFX_1/direct/501.wem", &wem(201, 10))], None);
    w.set(&mine.installed[0].id, true);
    assert_eq!(w.sync().notes, ["gachamod didn't put SoundBank_SFX_1.pck in the game's folder, so nothing there changes and the mod stays out"]);
    assert_eq!(w.there(NEW_SFX), theirs);
    let found = by_hand(&w.db.lock().unwrap(), "zzz");
    assert_eq!(found.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["SoundBank_SFX_1.pck"]);
    let m = take_in(&w.db, &w.data, "zzz", &found[0].path).unwrap();
    assert_eq!((m.name.as_str(), m.enabled), ("SoundBank_SFX_1", true));
    w.sync();
    let now = sounds_in(&fs::read(at(&w.root, NEW_SFX)).unwrap());
    assert!(now.contains(&(10, 222, 5000)) && now.contains(&(501, 201, 10)), "theirs and the mod's: {now:?}");
    w.game_file("ZenlessZoneZero_Data/Persistent/audio_version_persist", r#"{"files":[{"remoteName":"Audio/Windows/Full/SoundBank_SFX_1.pck"}]}"#);
    assert!(by_hand(&w.db.lock().unwrap(), "zzz").is_empty());
}

// ── files of the game ──

/// Files that the game has under the same names: they go over those, and the game's own come back. Several colours are the player's to pick.
#[test]
fn files_of_the_game() {
    let w = World::new("ww");
    for n in ["CursorHi.png", "CursorNor.png"] { w.game_file(&format!("Client/Content/Aki/Cursor/{n}"), format!("own {n}")); }
    let before = w.whole();
    let red: &[(&str, &[u8])] = &[("Cursors/Red/CursorHi.png", b"red hi"), ("Cursors/Red/CursorNor.png", b"red nor"), ("Cursors/Blue/CursorHi.png", b"blue hi"), ("Cursors/Blue/CursorNor.png", b"blue nor")];
    let asked = w.put(&World::meta("Cursors", 1), red, None).needs_choice.unwrap();
    assert_eq!(asked.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(), ["Blue", "Red"]);
    let o = w.put(&World::meta("Cursors", 1), red, Some(1));
    let id = o.installed[0].id.clone();
    w.set(&id, true);
    w.sync();
    assert_eq!(w.there("Client/Content/Aki/Cursor/CursorHi.png").as_deref(), Some("red hi"));
    assert_eq!(w.there("Client/Content/Aki/Cursor/CursorHi.png.gachamod-original").as_deref(), Some("own CursorHi.png"));
    // an update of the game put its own back: that one is the game's now, and the mod goes over it again
    w.game_file("Client/Content/Aki/Cursor/CursorHi.png", "own of the new version");
    w.sync();
    assert_eq!((w.there("Client/Content/Aki/Cursor/CursorHi.png").as_deref(), w.there("Client/Content/Aki/Cursor/CursorHi.png.gachamod-original").as_deref()), (Some("red hi"), Some("own of the new version")));
    // a start without mods, and the uninstaller
    super::sync(&w.db, "ww", false).unwrap();
    assert_eq!(w.there("Client/Content/Aki/Cursor/CursorHi.png").as_deref(), Some("own of the new version"));
    w.game_file("Client/Content/Aki/Cursor/CursorHi.png", "own CursorHi.png");
    assert_eq!(w.whole(), before);
    w.sync();
    assert!(out::take_out_all(&w.data).is_empty());
    assert_eq!((w.whole(), w.list()), (before.clone(), None));
    w.sync();
    assert_eq!(leave_game(&w.db, "ww").unwrap(), 0);
    assert_eq!(w.whole(), before);

    let w = World::new("p5x");
    w.game_file("client/OuterPackage/Media/Windows/ja_Crow.acb", "own");
    let o = w.put(&World::meta("Voice", 2), &[("ja_Crow.acb", b"new voice")], None);
    w.set(&o.installed[0].id, true);
    w.sync();
    assert_eq!(w.there("client/OuterPackage/Media/Windows/ja_Crow.acb").as_deref(), Some("new voice"));
    // laid out like the game's folder, with files it doesn't have yet
    let o = w.put(&World::meta("Texts", 3), &[("patch/client/OuterPackage/Bundles/Windows/000/a.bundle", b"text"), ("patch/readme.txt", b"x")], None);
    w.set(&o.installed[0].id, true);
    w.sync();
    assert_eq!(w.there("client/OuterPackage/Bundles/Windows/000/a.bundle").as_deref(), Some("text"));
    // a program among them: none of it goes in
    for (n, b) in [("client/pc/version.dll", b"x".as_slice()), ("client/OuterPackage/Media/Windows/x.acb", b"MZ")] {
        let o = w.put(&World::meta("Trojan", 4), &[("client/OuterPackage/Media/Windows/ja_Crow.acb", b"new"), (n, b)], None);
        assert!(o.installed.is_empty() && o.elsewhere.unwrap().contains("a program that would run inside the game"), "{n}");
    }
    let all = library::list(&w.db.lock().unwrap(), "p5x").unwrap();
    for m in all { library::set_enabled(&w.db.lock().unwrap(), "p5x", &[m.id], false).unwrap(); }
    w.sync();
    assert_eq!((w.there("client/OuterPackage/Media/Windows/ja_Crow.acb").as_deref(), at(&w.root, "client/OuterPackage/Bundles").exists()), (Some("own"), false));
}

/// Whatever the list says, no program and nothing outside the game's folder is touched.
#[test]
fn a_changed_list_harms_nobody() {
    let w = World::new("ww");
    let letter = w.data.parent().unwrap().join("letter.txt");
    fs::write(&letter, "theirs").unwrap();
    w.game_file("Client/Binaries/Win64/game.dll", "theirs");
    let stamp = |p: &Path| out::stamp(&fs::metadata(p).unwrap());
    let item = |p: PathBuf| { let (len, time) = stamp(&p); Item { path: p, len, time, ..Default::default() } };
    let dots = w.root.join("Client").join("..").join("..").join("letter.txt");
    let list = List { root: w.root.clone(), files: vec![item(letter.clone()), item(dots), item(at(&w.root, "Client/Binaries/Win64/game.dll"))], ..Default::default() };
    fs::create_dir_all(w.data.join(out::FOLDER)).unwrap();
    crate::xxmi::write_atomic(&list_of(&w.data, "ww"), &serde_json::to_vec(&list).unwrap()).unwrap();
    out::take_out_all(&w.data);
    assert!(letter.is_file() && w.there("Client/Binaries/Win64/game.dll").is_some());
    // a folder without a game in it is none
    let home = w.data.parent().unwrap().join("home");
    fs::create_dir_all(&home).unwrap();
    fs::write(home.join("save.txt"), "theirs").unwrap();
    assert!(!out::may_touch(&w.data, &home, &home.join("save.txt")) && out::may_touch(&w.data, &w.root, &at(&w.root, "Client/new/a.png")));
}

// ── ReShade ──

#[test]
fn a_reshade_preset_with_its_effects() {
    if crate::reshade::way("zzz").is_none() { return; }
    let w = World::new("zzz");
    let fx = |rel: &str, b: &str| { let p = crate::reshade::effects(&w.data).join(rel); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, b).unwrap(); };
    fx("crosire~reshade-shaders/Shaders/ReShade.fxh", "standard");
    let preset = b"PreprocessorDefinitions=\nTechniques=Glow@Glow.fx\n[Glow.fx]\nAmount=1\n";
    let files: &[(&str, &[u8])] = &[("reshade-shaders/Preset/Warm.ini", preset), ("reshade-shaders/Shaders/Glow.fx", b"glow"), ("reshade-shaders/Shaders/ReShade.fxh", b"standard"), ("reshade-shaders/Textures/lut.png", b"lut"), ("shot.jpg", b"x"), ("inject.exe", b"x")];
    let o = w.put(&World::meta("Warm", 1), files, None);
    assert_eq!((o.installed[0].goes, o.next.clone(), o.notes.as_slice()), (Some(Goes::Reshade), Some(NextStep::ReShade), ["Turn ReShade on in Settings, ReShade to see it".to_string()].as_slice()));
    let id = o.installed[0].id.clone();
    w.set(&id, true);
    w.sync();
    let home = crate::reshade::home(&w.data, "zzz");
    let used = || crate::reshade::in_use(&home);
    assert_eq!((fs::read(home.join("presets/Warm.ini")).unwrap().as_slice(), used().as_deref()), (preset.as_slice(), Some("Warm")));
    let own: Vec<String> = files_in(&crate::reshade::effects(&w.data)).iter().map(|f| name_of(f)).collect();
    assert_eq!(own, ["ReShade.fxh", "Glow.fx", "lut.png"], "not the one that is there already, and no program");
    // a slider moved in the game
    fs::write(home.join("presets/Warm.ini"), String::from_utf8_lossy(preset).replace("Amount=1", "Amount=3")).unwrap();
    w.set(&id, false);
    w.sync();
    assert!(!home.join("presets/Warm.ini").exists() && used().as_deref() == Some("My look"));
    w.set(&id, true);
    w.sync();
    assert!(fs::read_to_string(home.join("presets/Warm.ini")).unwrap().contains("Amount=3"));
    // the player's own preset of that name stays theirs
    w.set(&id, false);
    w.sync();
    fs::write(home.join("presets/Warm.ini"), "Techniques=Mine@Mine.fx\n").unwrap();
    w.set(&id, true);
    w.sync();
    assert_eq!((fs::read_to_string(home.join("presets/Warm.ini")).unwrap().as_str(), used().as_deref()), ("Techniques=Mine@Mine.fx\n", Some("Warm 2")));
    assert_eq!(w.sync(), Synced::default());
}

/// Real downloads in the folder GACHAMOD_REAL_DOWNLOADS, named by their file id, each through the real install, on, off and removed. What
/// came out is printed, and the game's folder ends as it began.
#[test]
#[ignore]
fn real_downloads() {
    let from = PathBuf::from(std::env::var_os("GACHAMOD_REAL_DOWNLOADS").expect("the folder"));
    let pckage = std::env::var_os("GACHAMOD_REAL_GAME").map(PathBuf::from);
    let mut all: Vec<PathBuf> = fs::read_dir(from).unwrap().flatten().map(|e| e.path()).filter(|p| p.is_file()).collect();
    all.sort();
    for f in all {
        let head = String::from_utf8_lossy(&fs::read(&f).unwrap()[..2]).into_owned();
        let game: &'static str = match name_of(&f).as_str() { "1853647" | "1941480" | "1937521" | "1910346" | "1935436" => "ef", "1381451" | "1617876" | "1431262" | "1217709" | "1201779" | "1540488" | "1427959" => "ww", "1733556" => "p5x", _ => "zzz" };
        let w = World::new(game);
        match game {
            "ef" => { w.game_file("plugin/eff.dll", "x"); }
            "ww" => { w.game_file(ENGINE, "[Core.System]\r\nPaths=../../../Engine/Content\r\n"); for n in ["Hi", "Nor", "Pre"] { for s in ["", "@1.25x", "@1.5x", "@2x"] { w.game_file(&format!("Client/Content/Aki/Cursor/Cursor{n}{s}.png"), "own"); } } }
            "p5x" => w.game_file("client/OuterPackage/Media/Windows/ja_Crow.acb", "own"),
            _ => if let Some(g) = &pckage {
                for p in ["SoundBank_SFX_1.pck", "SoundBank_SFX_11.pck", "En/SoundBank_En_0.pck"] {
                    let rel = format!("ZenlessZoneZero_Data/StreamingAssets/Audio/Windows/Full/{p}");
                    fs::create_dir_all(at(&w.root, &rel).parent().unwrap()).unwrap();
                    if at(g, &rel).is_file() { fs::copy(at(g, &rel), at(&w.root, &rel)).unwrap(); }
                }
            }
        }
        let photo = || -> Vec<(String, u64)> { files_in(&w.root).iter().map(|f| (rel_of(&w.root, f), fs::metadata(f).unwrap().len())).collect() };
        let before = photo();
        let s = install::stage_any(&w.data, &f).unwrap();
        let o = install::place_all(&w.db, &w.data, game, &s, &World::meta("Real", 7)).unwrap();
        let asked = o.needs_choice.as_ref().map(|c| c.iter().map(|c| c.label.clone()).collect::<Vec<_>>());
        let o = match &o.needs_choice { Some(c) => install::place(&w.db, &w.data, game, &s, &World::meta("Real", 7), &[c[0].key.clone()]).unwrap(), None => o };
        println!("== {} {head} {game}: asked {asked:?}, goes {:?}, notes {:?}, elsewhere {:?}", name_of(&f), o.installed.first().map(|m| m.goes), o.notes, o.elsewhere);
        let Some(m) = o.installed.first() else { continue };
        w.set(&m.id, true);
        let t = Instant::now();
        let s = w.sync();
        println!("   {s:?} in {:?}: {:?}", t.elapsed(), photo().iter().filter(|p| !before.contains(p)).take(6).collect::<Vec<_>>());
        if m.goes == Some(Goes::Settings) { println!("   {}", w.there(ENGINE).unwrap_or_default().lines().take(12).collect::<Vec<_>>().join(" / ")); }
        if m.goes == Some(Goes::Reshade) { println!("   presets {:?}, in use {:?}", files_in(&crate::reshade::home(&w.data, game).join("presets")).iter().map(|f| name_of(f)).collect::<Vec<_>>(), crate::reshade::in_use(&crate::reshade::home(&w.data, game))); }
        w.set(&m.id, false);
        w.sync();
        assert_eq!(photo(), before, "{}", name_of(&f));
        library::remove(&w.db.lock().unwrap(), &w.data, game, std::slice::from_ref(&m.id), "removed").unwrap();
    }
}

/// A preset on a page of a game whose mods are `.pak` sets has no place there: the queue goes on to the page's next file.
#[test]
fn a_preset_is_no_mod_for_an_unreal_game() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("Night.ini"), "Techniques=Bloom@Bloom.fx\nPreprocessorDefinitions=\n\n[Bloom.fx]\nfAmount=1.0\n").unwrap();
    let db: Shared = Arc::new(Mutex::new(Db::open(&dir.path().join("gachamod.sqlite")).unwrap()));
    assert_eq!(install::holds(&db, "zzz", dir.path(), &InstallMeta::default()), install::Holds::Mod);
    for g in ["nte", "sp"] { assert_eq!(install::holds(&db, g, dir.path(), &InstallMeta::default()), install::Holds::Nothing, "{g}"); }
}

/// gachamod or the PC stops at any moment, while mods go in or out: the next look puts the game's folder right, with nothing left over.
#[test]
fn a_stop_at_any_step_leaves_nothing_behind() {
    let w = World::new("ww");
    let cursor = "Client/Content/Aki/Cursor/CursorHi.png";
    w.game_file(cursor, "own");
    w.game_file(ENGINE, "[SystemSettings]\r\nr.Mine=1\r\nr.Fog=1\r\n");
    let everything = || { let mut v: Vec<(String, Vec<u8>)> = walkdir::WalkDir::new(&w.root).sort_by_file_name().into_iter().flatten().map(|e| (rel_of(&w.root, e.path()), fs::read(e.path()).unwrap_or_default())).collect(); v.sort(); v };
    let before = everything();
    let a = w.put(&World::meta("Red", 1), &[("CursorHi.png", b"red")], None).installed[0].id.clone();
    let b = w.put(&World::meta("Faster", 2), &[("Engine.ini", b"[SystemSettings]\nr.Fog=0\n[New]\nr.X=1\n"), ("Scalability.ini", b"[S]\na=1\n")], None).installed[0].id.clone();
    let c = w.put(&World::meta("Slower", 3), &[("Engine.ini", b"[SystemSettings]\nr.Fog=2\nr.Y=1\n")], None).installed[0].id.clone();
    let d = w.put(&World::meta("Laid out", 4), &[("Client/Content/New/Deep/a.bundle", b"new")], None).installed.first().map(|m| m.id.clone());
    let set = |on: &[&String]| { for m in [&a, &b, &c].into_iter().chain(&d) { w.set(m, on.contains(&m)); } };
    let stop = |n: u32| { out::STOP_AT.with(|s| s.set(Some(n))); let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| w.sync())); out::STOP_AT.with(|s| s.set(None)); r.is_err() };
    let all: Vec<&String> = [&a, &b].into_iter().chain(&d).collect();
    // in, from one set of mods to another, and out
    for (from, to) in [(vec![], all.clone()), (all.clone(), vec![&c]), (all.clone(), vec![])] {
        let mut steps = 0;
        for n in 0.. {
            set(&from);
            w.sync();
            set(&to);
            let stopped = stop(n);
            // the player turned everything off before the next look
            set(&[]);
            w.sync();
            assert_eq!(everything(), before, "from {} to {} mods, stopped at {n}", from.len(), to.len());
            assert!(w.list().is_none());
            if !stopped { break; }
            steps += 1;
        }
        assert!(steps > 3, "{steps}");
    }
}
