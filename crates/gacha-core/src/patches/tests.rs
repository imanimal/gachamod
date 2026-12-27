//! The files from GitHub, from the address to a repaired mod: a folder on this PC, handed out by a small server the way GitHub does,
//! stands in for the real one. No test here goes online.

use super::*;
use crate::db::Shared;
use crate::fixes::{self, ModHealth};
use crate::model::ModEntry;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

/// What the files said last is one for the whole program, so the tests that change it take turns.
pub(crate) fn alone() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    TURN.lock().unwrap_or_else(|e| e.into_inner())
}

const EMPTY: &str = "{\n  \"updated\": \"2026-12-25\",\n  \"games\": {}\n}\n";

/// GitHub's part: files with a tag, and "not changed" for who has that tag already. `said`: file and answer of each request.
struct Github { dir: PathBuf, base: String, said: Arc<Mutex<Vec<(String, u16)>>> }
impl Github {
    fn new(root: &std::path::Path) -> Github {
        let (dir, said) = (root.join("github"), Arc::new(Mutex::new(Vec::new())));
        std::fs::create_dir_all(&dir).unwrap();
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/main/curated", l.local_addr().unwrap());
        let (from, log) = (dir.clone(), said.clone());
        std::thread::spawn(move || for mut s in l.incoming().flatten() {
            let mut lines = BufReader::new(s.try_clone().unwrap()).lines().map_while(|l| l.ok()).take_while(|l| !l.is_empty());
            let Some(file) = lines.next().and_then(|l| Some(l.split(' ').nth(1)?.rsplit('/').next()?.to_string())) else { continue };
            let has = lines.filter_map(|l| Some(l.to_lowercase().strip_prefix("if-none-match:")?.trim().to_string())).last();
            let text = std::fs::read(from.join(&file)).ok();
            let tag = text.as_ref().map(|t| format!("\"{:08x}\"", crc32fast::hash(t)));
            let (code, body) = match text { None => (404, Vec::new()), Some(_) if has == tag => (304, Vec::new()), Some(t) => (200, t) };
            log.lock().unwrap().push((file, code));
            let _ = write!(s, "HTTP/1.1 {code} X\r\n{}Content-Length: {}\r\nConnection: close\r\n\r\n", tag.map(|t| format!("ETag: {t}\r\n")).unwrap_or_default(), body.len());
            let _ = s.write_all(&body);
        });
        Github { dir, base, said }
    }
    fn put(&self, file: &str, text: &str) { std::fs::write(self.dir.join(file), text).unwrap(); }
    fn answers(&self) -> BTreeMap<String, u16> { std::mem::take(&mut *self.said.lock().unwrap()).into_iter().collect() }
}

/// A player's PC with a library of one game, and everything as if gachamod had just been installed.
struct Player { root: PathBuf, db: Shared, game: &'static str, github: Github }
impl Player {
    fn new(game: &'static str) -> Player {
        let root = std::env::temp_dir().join(format!("gachamod-patches-{}", crate::library::new_id()));
        std::fs::create_dir_all(root.join("Mods")).unwrap();
        let db = Db::open(&root.join("gachamod.db")).unwrap();
        crate::games::save_paths(&db, game, &crate::games::GamePaths { mods_dir: Some(root.join("Mods").to_string_lossy().into_owned()), ..Default::default() }).unwrap();
        let github = Github::new(&root);
        load(&db);
        fixes::forget_all();
        Player { root, db: Arc::new(Mutex::new(db)), game, github }
    }
    /// What "Check now" does.
    fn look(&self) -> News { self.look_at(&self.github.base) }
    fn look_at(&self, base: &str) -> News {
        let ask = due(&self.db.lock().unwrap(), true).unwrap().unwrap();
        let http = reqwest::Client::builder().no_proxy().build().unwrap();
        let came = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(fetch_from(&http, base, &ask));
        take(&self.db.lock().unwrap(), ask, came).unwrap()
    }
    fn put(&self, character: &str, name: &str, ini: &str) -> ModEntry {
        let dir = self.root.join("Mods").join(character).join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("mod.ini"), ini).unwrap();
        self.find(name)
    }
    fn find(&self, name: &str) -> ModEntry { crate::library::scan(&self.db, self.game).unwrap().into_iter().find(|m| m.name == name).unwrap() }
    fn says(&self, m: &ModEntry) -> Option<ModHealth> { fixes::health(&self.db, self.game).unwrap().into_iter().find(|h| h.mod_id == m.id) }
}
impl Drop for Player { fn drop(&mut self) { fixes::forget_all(); crate::votes::forget(); let _ = std::fs::remove_dir_all(&self.root); } }

/// As XXMI's tools write a part.
fn leg(ib: &str, blend: &str) -> String {
    format!("[TextureOverrideLegBlend]\r\nhash = {blend}\r\nvb2 = ResourceLegBlend\r\n[TextureOverrideLegIB]\r\nhash = {ib}\r\nmatch_first_index = 0\r\nib = ResourceLegIB\r\ndrawindexed = 3, 0, 0\r\n")
}

/// The built-in data calls both of these today's hashes. The game version is made up, and so are the new ones.
const LEG: [&str; 2] = ["24a512cb", "3841a909"];
fn update(pairs: &[(&str, &str, &str)]) -> String {
    let pairs: Vec<String> = pairs.iter().map(|(old, new, kind)| format!(r#"{{"version":"9.1","old":"{old}","new":"{new}","character":"Remielle Moonlight Whispers","part":"Leg","kind":"{kind}","uses":[0,7]}}"#)).collect();
    format!(r#"{{"updated":"2099-01-01T08:00Z","games":{{"zzz":{{"version":"9.1","pairs":[{}]}}}}}}"#, pairs.join(","))
}

/// The whole way: a game update breaks a mod, the hashes come from GitHub into a program that knows nothing of the update, and the mod is
/// fixed. Then the fix turns out to be a bad one and is switched off the same way.
#[test]
fn a_mod_an_update_broke_is_fixed_without_a_new_build() {
    let _turn = alone();
    let p = Player::new("zzz");
    for f in ["fixes.json", "rules.json", "characters.json", "known-bad.json", "games.json"] { p.github.put(f, EMPTY); }
    p.github.put("votes.json", "{}");
    let m = p.put("Remielle", "Moonlight Legs", &leg(LEG[0], LEG[1]));
    assert_eq!(p.look().refused, Vec::<String>::new());
    assert!(p.says(&m).is_none(), "nothing is wrong with it before the update");
    p.github.answers();

    p.github.put("fixes.json", &update(&[(LEG[0], "aa00b1c2", "ib"), (LEG[1], "aa00b1c3", "blend")]));
    let news = p.look();
    assert_eq!((news.fixes, news.characters, news.games, news.offline, news.at.is_some()), (true, false, false, false, true));
    // only what changed was sent
    let said = p.github.answers();
    assert!(said.len() == 6 && said.iter().all(|(f, code)| *code == if f == "fixes.json" { 200 } else { 304 }), "{said:?}");
    let h = p.says(&m).expect("broken by the update");
    assert_eq!((h.status.as_str(), h.since.as_deref(), h.swaps, h.reviewed, h.auto), ("broken", Some("9.1"), 2, true, true));
    let done = fixes::fix(&p.db, "zzz", &[m.id.clone()]).unwrap();
    assert_eq!((done.changed.len(), done.skipped.len()), (1, 0));
    let ini = std::fs::read_to_string(PathBuf::from(&m.path).join("mod.ini")).unwrap();
    assert!(ini.contains("\r\nhash = aa00b1c2\r\n") && ini.contains("\r\nhash = aa00b1c3\r\n"), "{ini}");
    assert_eq!(p.says(&m).unwrap().status, "fixed");
    // with a copy from before, as every fix
    crate::backups::restore(&p.db.lock().unwrap(), &done.changed[0].backup.id).unwrap();
    assert_eq!(std::fs::read_to_string(PathBuf::from(&m.path).join("mod.ini")).unwrap(), leg(LEG[0], LEG[1]));
    assert!(!p.look().fixes, "the same again is no news");

    // the fix breaks mods: off, for this character or for everybody
    for who in [r#""character":"Remielle Moonlight Whispers","#, ""] {
        p.github.put("known-bad.json", &format!(r#"{{"updated":"2099-01-0{}","games":{{"zzz":{{"fixes":[{{"version":"9.1",{who}"note":"legs gone"}}]}}}}}}"#, 1 + who.len().min(1)));
        assert!(p.look().fixes);
        let h = p.says(&m).unwrap();
        assert_eq!((h.status.as_str(), h.auto, h.reviewed, h.tool, h.reasons[0].as_str()), ("unfixable", false, false, None, "gachamod's fix for 9.1 broke mods, so it's off for now"));
        let left = fixes::fix(&p.db, "zzz", &[m.id.clone()]).unwrap();
        assert_eq!((left.changed.len(), left.skipped[0].reason.as_str()), (0, "gachamod's fix for 9.1 broke mods, so it's off for now"));
        assert_eq!(std::fs::read_to_string(PathBuf::from(&m.path).join("mod.ini")).unwrap(), leg(LEG[0], LEG[1]));
    }
    // a start later, without a network, all of that is still known
    fixes::forget_all();
    assert!(p.says(&m).is_none());
    load(&p.db.lock().unwrap());
    fixes::forget_tables();
    assert_eq!(p.says(&m).unwrap().status, "unfixable");
    p.github.put("known-bad.json", &EMPTY.replace("2026-12-25", "2099-01-03"));
    assert!(p.look().fixes);
    assert_eq!(p.says(&m).unwrap().status, "broken", "and on again");
}

/// Players say how a fix went: the numbers come the same way, stand on the fix before it's made and in the history, and one that failed for
/// most of them is never made by itself.
#[test]
fn a_fix_that_fails_for_most_players_is_only_offered() {
    let _turn = alone();
    let p = Player::new("zzz");
    let m = p.put("Remielle", "Moonlight Legs", &leg(LEG[0], LEG[1]));
    p.github.put("fixes.json", &update(&[(LEG[0], "aa00b1c2", "ib"), (LEG[1], "aa00b1c3", "blend")]));
    p.look();
    const FIX: &str = "zzz/9.1/remiellemoonlightwhispers";
    let install = || { let mut notes = Vec::new(); fixes::at_install(&p.db, "zzz", &[m.clone()], &mut notes); notes };
    let said = |yes: u32, no: u32| {
        p.github.put("votes.json", &format!(r#"{{"{FIX}":{{"yes":{yes},"no":{no}}}}}"#));
        let news = p.look();
        assert!(!news.fixes && news.refused.is_empty());
        let h = p.says(&m).unwrap();
        (h.votes.map(|v| (v.yes, v.no, v.fails)), h.auto, h.reviewed)
    };
    assert_eq!(said(0, 0), (None, true, true));
    assert_eq!(said(0, 9), (None, true, true), "nine players are too few to say anything");
    assert_eq!(said(5, 5), (Some((5, 5, false)), true, true), "half isn't most");
    assert_eq!(said(4, 6), (Some((4, 6, true)), false, false));
    assert_eq!(install(), ["Made for an older game version, and parts can look broken until you try the fix"]);
    assert!(std::fs::read_to_string(PathBuf::from(&m.path).join("mod.ini")).unwrap() == leg(LEG[0], LEG[1]), "it left the mod alone");
    // by hand it still works, and the history has its name and the numbers, also after a start without a network
    assert_eq!(fixes::fix(&p.db, "zzz", &[m.id.clone()]).unwrap().changed.len(), 1);
    let made = || { let l = crate::fixlog::history(&p.db, "zzz").unwrap(); (l[0].fix.clone(), l[0].votes.map(|v| (v.yes, v.no))) };
    assert_eq!(made(), (Some(FIX.into()), Some((4, 6))));
    crate::votes::forget();
    assert_eq!(made().1, None);
    load(&p.db.lock().unwrap());
    assert_eq!(made().1, Some((4, 6)));
    let backup = crate::fixlog::history(&p.db, "zzz").unwrap()[0].backup.clone().unwrap();
    crate::backups::restore(&p.db.lock().unwrap(), &backup).unwrap();
    assert_eq!(said(41, 4), (Some((41, 4, false)), true, true));
    assert_eq!(install(), ["Fixed for the current game version"]);
}

#[test]
fn offline_or_with_a_bad_file_the_last_copy_stays() {
    let _turn = alone();
    let p = Player::new("zzz");
    let m = p.put("Remielle", "Moonlight Legs", &leg(LEG[0], LEG[1]));
    // a file that isn't there is nothing wrong
    p.github.put("fixes.json", &update(&[(LEG[0], "aa00b1c2", "ib")]));
    let first = p.look();
    assert!(first.fixes && !first.offline && first.refused.is_empty());
    let state = || state(&p.db.lock().unwrap()).unwrap();
    let was = state();
    // nobody answers
    let news = p.look_at("http://127.0.0.1:9/main/curated");
    assert_eq!((news.offline, news.fixes, news.at), (true, false, first.at));
    assert_eq!(p.says(&m).unwrap().swaps, 1);
    assert_eq!(state().tags, was.tags);
    // a field nobody has heard of, a cut-off file, an error page: that file is left out, and the others still come
    for text in [update(&[]).replace("\"version\"", "\"run\":\"x\",\"version\""), update(&[])[..40].to_string(), "<html>".into(), " ".repeat(2 << 20)] {
        p.github.put("fixes.json", &text);
        p.github.put("rules.json", &EMPTY.replace("2026-12-25", &format!("2099-01-01T{:02}:00Z", text.len() % 24)));
        p.github.answers();
        let news = p.look();
        assert_eq!((news.refused, news.offline), (vec!["fixes.json".to_string()], false));
        assert_eq!(p.github.answers()["rules.json"], 200);
        assert_eq!(p.says(&m).unwrap().swaps, 1, "what the last good one said");
        // and it isn't sent again until it changes
        p.look();
        assert_eq!(p.github.answers()["fixes.json"], 304);
    }
}

#[test]
fn it_looks_every_two_hours_and_at_once_after_a_game_update() {
    let _turn = alone();
    let p = Player::new("zzz");
    let game = p.root.join("ZenlessZoneZero Game");
    std::fs::create_dir_all(&game).unwrap();
    let exe = game.join(crate::games::def("zzz").unwrap().exe_names[0]);
    std::fs::write(&exe, b"MZ").unwrap();
    let d = || p.db.lock().unwrap();
    let mut paths = crate::games::paths(&d(), "zzz").unwrap();
    paths.game_dir = Some(game.to_string_lossy().into_owned());
    crate::games::save_paths(&d(), "zzz", &paths).unwrap();
    let is_due = || due(&d(), false).unwrap().is_some();
    assert!(is_due(), "never asked");
    let at = p.look().at.unwrap();
    assert!(!is_due());
    // the launcher writes the new version down even when the exe stays the same
    std::fs::write(game.join("config.ini"), "game_version=9.1.0").unwrap();
    assert!(is_due());
    // it stays due until GitHub answered
    p.look_at("http://127.0.0.1:9/main/curated");
    assert!(is_due());
    p.look();
    assert!(!is_due());
    std::fs::File::options().write(true).open(&exe).unwrap().set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(2_000_000_000)).unwrap();
    assert!(is_due());
    p.look();
    let with = |f: &dyn Fn(&mut State)| { let mut s = state(&d()).unwrap(); f(&mut s); d().set_setting_json(STATE, &s).unwrap(); };
    with(&|s| s.at = at - EVERY - 5);
    assert!(is_due());
    // a clock that was wrong
    with(&|s| s.at = at + 90 * 86400);
    assert!(is_due());
    // another version of gachamod can take a file this one refused, so it asks for all of them
    with(&|s| { s.at = crate::db::now(); s.app = "0.0.1".into(); s.tags.insert("rules.json".into(), "\"1\"".into()); });
    assert!(due(&d(), false).unwrap().unwrap().state.tags.is_empty());
}

/// A game without hashes has no list of fixes. A mod that crashes it says so among the problems of its files, and when it's installed.
#[test]
fn a_mod_that_crashes_a_game_without_hashes_says_so() {
    let _turn = alone();
    let p = Player::new("nte");
    let dir = p.root.join("Mods").join("Zero").join("Coat");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("coat.pak"), b"x").unwrap();
    let mut m = p.find("Coat");
    let mut sidecar = crate::library::read_sidecar(&dir).unwrap();
    sidecar.source = Some(crate::model::ModSource { site: "gamebanana".into(), mod_id: 77, ..Default::default() });
    crate::library::write_sidecar(&dir, &sidecar).unwrap();
    m.source = sidecar.source;
    p.find("Coat");
    let kinds = || crate::ini::lint(&p.db.lock().unwrap(), "nte").unwrap().into_iter().flat_map(|m| m.problems).filter(|x| x.kind == "harmful").map(|x| x.detail).collect::<Vec<_>>();
    assert!(kinds().is_empty());
    p.github.put("known-bad.json", r#"{"updated":"2099-01-01","games":{"nte":{"mods":[{"id":77,"why":"crash","since":"9.1"}]}}}"#);
    assert!(p.look().fixes);
    assert_eq!(kinds(), ["This mod crashes the game since 9.1"]);
    let mut notes = Vec::new();
    fixes::at_install(&p.db, "nte", &[m], &mut notes);
    assert_eq!(notes, ["This mod crashes the game since 9.1"]);
    assert!(fixes::health(&p.db, "nte").unwrap().is_empty());
}

/// A new character: in a folder of its own name it was always found, and now by the names people give it, with its model and its outfit.
#[test]
fn mods_of_a_new_character_are_told_apart() {
    let _turn = alone();
    let p = Player::new("pgr");
    let ini = |h: &str| format!("[TextureOverrideBody]\nhash = {h}\nib = ResourceBody\ndrawindexed = 3, 0, 0\n[TextureOverrideCoat]\nhash = bb00c1d3\nib = ResourceCoat\ndrawindexed = 3, 0, 0\n");
    let m = p.put("Mothwing", "Moonrise", &ini("bb00c1d2"));
    assert_ne!(m.character.as_deref(), Some("Testa Nova"));
    p.github.put("characters.json", r#"{"updated":"2099-01-01","games":{"pgr":{
        "names":[{"name":"Testa Nova","ids":["9001"],"aka":["Mothwing","新星"]}],
        "models":{"Testa Nova":{"n":900,"own":"bb00c1d2 bb00c1d3 bb00c1d4","look":"bb00c1d2 bb00c1d4"}},
        "bodies":{"Testa Nova":{"":"bb00c1d2 bb00c1d4"}},
        "outfits":[{"character":"Testa Nova","outfits":[{"id":"night-shift","name":"Night Shift","since":"9.1"}]}],
        "outfit_hashes":{"Testa Nova":{"default":"bb00c1d2","night-shift":"bb00c1d4"}}}}}"#);
    let news = p.look();
    assert_eq!((news.characters, news.fixes, news.refused.len()), (true, false, 0));
    let m = p.find("Moonrise");
    assert_eq!((m.character.as_deref(), m.outfit.as_deref()), (Some("Testa Nova"), None));
    assert_eq!(p.put("Mothwing", "Late", &ini("bb00c1d4")).outfit.as_deref(), Some("night-shift"));
    assert_eq!(crate::aliases::Matcher::new("pgr", &[]).by_id("9001").as_deref(), Some("Testa Nova"));
    assert!(crate::live::knows_part("pgr", "Testa Nova", "bb00c1d3") && !crate::live::knows_part("pgr", "Lucia", "bb00c1d3"));
    assert!(crate::library::a_skin(&m));
    let added = &crate::remote_characters::added()["pgr"];
    assert_eq!((added.names[0].aka[0].as_str(), added.outfits[0].outfits[0].name.as_str()), ("Mothwing", "Night Shift"));
}
