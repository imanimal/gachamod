use super::*;
use crate::backups;
use crate::model::{ModSource, Sidecar};
use crate::patches::tests::alone;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// What this version says about a fix, with these counts read from GitHub.
fn says(file: &str, fix: &str, page: Option<u64>) -> Option<(u32, u32, bool, bool)> {
    put(Some(parse(file).unwrap()));
    let v = about(fix, page).map(|v| (v.yes, v.no, v.own, v.fails));
    forget();
    v
}

#[test]
fn fewer_than_ten_answers_say_nothing() {
    let _turn = alone();
    let file = |yes: u32, no: u32| format!(r#"{{"zzz/3.0/belle":{{"yes":{yes},"no":{no}}}}}"#);
    let of = |yes, no| says(&file(yes, no), "zzz/3.0/belle", None);
    assert_eq!((of(0, 0), of(9, 0), of(0, 9), says("{}", "zzz/3.0/belle", None)), (None, None, None, None));
    assert_eq!((of(10, 0), of(41, 4)), (Some((10, 0, false, false)), Some((41, 4, false, false))));
    // more than half, never half
    assert_eq!((of(5, 5).unwrap().3, of(5, 6).unwrap().3, of(22, 23).unwrap().3), (false, true, true));
}

#[test]
fn a_mod_with_answers_of_its_own_goes_by_those() {
    let _turn = alone();
    let file = r#"{"zzz/3.0/belle":{"yes":41,"no":4},"zzz/3.0/belle#531212":{"yes":2,"no":9},"zzz/3.0/belle#7":{"yes":1,"no":2}}"#;
    assert_eq!(says(file, "zzz/3.0/belle", Some(531_212)), Some((2, 9, true, true)));
    assert_eq!(says(file, "zzz/3.0/belle", Some(7)), Some((41, 4, false, false)));
    // before a download, a fixer's newest file counts, by number and not by letters
    let fixer = r#"{"zzz/fixer/a@99":{"yes":0,"no":30},"zzz/fixer/a@812":{"yes":12,"no":1},"zzz/fixer/a@812#5":{"yes":1,"no":11},"zzz/fixer/ab@9999":{"yes":0,"no":11}}"#;
    put(Some(parse(fixer).unwrap()));
    let of = |page| about_fixer("zzz/fixer/a", page).map(|v| (v.yes, v.no));
    let (any, five, none) = (of(None), of(Some(5)), about_fixer("zzz/fixer/b", None));
    forget();
    assert_eq!((any, five, none), (Some((12, 1)), Some((1, 11)), None));
}

#[test]
fn a_file_that_does_not_fit_is_refused() {
    parse(BUNDLED).unwrap();
    for text in ["", "[]", r#"{"zzz/3.0/belle":{"yes":-1,"no":4}}"#, r#"{"zzz/3.0/belle":{"yes":41}}"#, r#"{"zzz/3.0/belle":{"yes":41,"no":4,"note":"x"}}"#, r#"{"zzz\\\\3.0":{"yes":41,"no":4}}"#, r#"{"belle":{"yes":41,"no":4}}"#] {
        assert!(parse(text).is_err(), "{text}");
    }
    assert!(parse(&format!("{{}}{}", " ".repeat(MAX_BYTES))).is_err());
}

struct Pc { _d: tempfile::TempDir, file: PathBuf, db: Shared, id: String, dir: PathBuf }
/// A PC with one mod from GameBanana, "Private Maid".
fn pc() -> Pc {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("Mods").join("Private Maid");
    std::fs::create_dir_all(&dir).unwrap();
    let source = ModSource { site: "gamebanana".into(), mod_id: 531_212, remote_updated: Some(1_790_000_000), ..Default::default() };
    crate::library::write_sidecar(&dir, &Sidecar { id: crate::library::new_id(), source: Some(source), ..Default::default() }).unwrap();
    std::fs::write(dir.join("mod.ini"), "[TextureOverrideBody]\nhash = 11111111\nib = ResourceBody\n").unwrap();
    let file = d.path().join("gachamod.db");
    let db = Db::open(&file).unwrap();
    crate::games::save_paths(&db, "zzz", &crate::games::GamePaths { mods_dir: Some(d.path().join("Mods").to_string_lossy().into_owned()), ..Default::default() }).unwrap();
    let db: Shared = Arc::new(Mutex::new(db));
    let id = crate::library::scan(&db, "zzz").unwrap()[0].id.clone();
    Pc { _d: d, file, db, id, dir }
}
/// A fix of the mod's file, as gachamod makes one, and its entry in the history.
fn fixed(db: &Shared, id: &str, dir: &Path, hash: &str) -> Made {
    {
        let d = db.lock().unwrap();
        let b = backups::take_fix(&d, "zzz", id, dir, &["mod.ini".into()], "Fixed Private Maid for the game update (1 hash)").unwrap();
        backups::known_as(&d, b, Some("zzz/3.0/belle".into()));
    }
    std::fs::write(dir.join("mod.ini"), format!("[TextureOverrideBody]\nhash = {hash}\nib = ResourceBody\n")).unwrap();
    fixlog::history(db, "zzz").unwrap()[0].clone()
}

#[test]
fn an_answer_goes_out_once_and_again_when_it_changes() {
    let p = pc();
    let made = fixed(&p.db, &p.id, &p.dir, "22222222");
    assert_eq!((made.fix.as_deref(), made.vote), (Some("zzz/3.0/belle"), None));
    let send = || { let d = p.db.lock().unwrap(); let l = unsent(&d).unwrap(); mark_sent(&d, &l).unwrap(); l.into_iter().map(|v| v.event).collect::<Vec<_>>() };
    let say = |works| vote(&p.db.lock().unwrap(), "zzz", made.id, works).unwrap();
    assert!(send().is_empty());
    say(Some(true));
    let sent = send();
    let first = sent[0]["properties"].clone();
    assert_eq!((sent.len(), &sent[0]["event"]), (1, &json!("fix vote")));
    assert_eq!((&first["fix"], &first["game"], &first["mod"], &first["mod_file"], &first["works"]), (&json!("zzz/3.0/belle"), &json!("zzz"), &json!(531_212), &json!(1_790_000_000), &json!("yes")));
    assert_eq!(first["app_version"], json!(crate::APP_VERSION));
    let text = sent[0].to_string();
    assert!(!text.contains("Maid") && !text.contains("Mods") && !text.contains(&p.dir.parent().unwrap().parent().unwrap().file_name().unwrap().to_string_lossy().into_owned()), "{text}");
    assert!(send().is_empty(), "once is enough");
    // pressed back and forth between two sends: only what stands goes
    say(Some(false)); say(None); say(Some(false));
    let sent = send();
    assert_eq!((sent.len(), &sent[0]["properties"]["works"], &sent[0]["properties"]["voter"]), (1, &json!("no"), &first["voter"]));
    say(None);
    assert_eq!(send()[0]["properties"]["works"], json!("taken back"));
    // given and taken back before anything went: nothing to say
    say(Some(true)); say(None);
    assert!(send().is_empty());
    assert!(vote(&p.db.lock().unwrap(), "gi", made.id, Some(true)).is_err());
    // with usage counts off, the answers of one player still belong together, and to nothing else
    let d = p.db.lock().unwrap();
    crate::telemetry::set(&d, Some(false), None).unwrap();
    vote(&d, "zzz", made.id, Some(true)).unwrap();
    let e = unsent(&d).unwrap().remove(0).event;
    assert_eq!(e["properties"]["voter"], first["voter"]);
    assert!(e["properties"]["distinct_id"] != first["distinct_id"] && e["properties"]["distinct_id"] != first["voter"]);
}

#[test]
fn an_answer_is_there_after_a_restart_and_after_an_update_of_the_mod() {
    let p = pc();
    let made = fixed(&p.db, &p.id, &p.dir, "22222222");
    vote(&p.db.lock().unwrap(), "zzz", made.id, Some(true)).unwrap();
    { let d = p.db.lock().unwrap(); let l = unsent(&d).unwrap(); mark_sent(&d, &l).unwrap(); }
    let again: Shared = Arc::new(Mutex::new(Db::open(&p.file).unwrap()));
    assert_eq!(fixlog::history(&again, "zzz").unwrap()[0].vote, Some(true));
    // the mod has a newer file by now: the answer it takes the place of was about the old one
    let mut car = crate::library::read_sidecar(&p.dir).unwrap();
    car.source.as_mut().unwrap().remote_updated = Some(1_799_000_000);
    crate::library::write_sidecar(&p.dir, &car).unwrap();
    crate::library::scan(&again, "zzz").unwrap();
    let d = again.lock().unwrap();
    vote(&d, "zzz", made.id, Some(false)).unwrap();
    let e = &unsent(&d).unwrap()[0].event["properties"];
    assert_eq!((&e["works"], &e["mod_file"]), (&json!("no"), &json!(1_790_000_000)));
}

#[test]
fn a_mods_details_ask_once_the_game_ran_and_closed_after_the_fix() {
    let p = pc();
    let asks = || question(&p.db, "zzz", &p.id).unwrap().map(|m| m.id);
    let play = |from: i64, secs: i64| { let d = p.db.lock().unwrap(); game_state_at(&d, "zzz", true, from); let open = d.setting(&played_key("zzz")).unwrap(); game_state_at(&d, "zzz", false, from + secs); open };
    play(now() - 9000, 3600);
    let made = fixed(&p.db, &p.id, &p.dir, "22222222");
    assert_eq!(asks(), None, "the game wasn't open since");
    game_state_at(&p.db.lock().unwrap(), "zzz", true, now() + 100);
    assert_eq!(asks(), None, "it's still open");
    play(now() + 100, 20);
    assert_eq!(asks(), None, "it only crashed at the start");
    play(now() + 100, 3600);
    assert_eq!(asks(), Some(made.id));
    // answered, and taken back again
    vote(&p.db.lock().unwrap(), "zzz", made.id, Some(true)).unwrap();
    assert_eq!(asks(), None);
    vote(&p.db.lock().unwrap(), "zzz", made.id, None).unwrap();
    assert_eq!(asks(), Some(made.id));
    close_question(&p.db.lock().unwrap(), "zzz", made.id).unwrap();
    assert_eq!(asks(), None, "put away for good");
    assert!(unsent(&p.db.lock().unwrap()).unwrap().is_empty());
    // undone: nothing is there to look at
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let second = fixed(&p.db, &p.id, &p.dir, "33333333");
    play(now() + 100, 3600);
    assert_eq!(asks(), Some(second.id));
    backups::restore(&p.db.lock().unwrap(), second.backup.as_ref().unwrap()).unwrap();
    assert_ne!(asks(), Some(second.id));
}
