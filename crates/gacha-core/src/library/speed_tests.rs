//! How long the commands the pages wait on take with a thousand mods, in temp folders. Not part of the normal run:
//! `cargo test --release -p gacha-core speed_with_a_thousand_mods -- --ignored --nocapture` prints a table (medians of
//! five). Each mod has an ini of 40 overrides, a buffer and a preview; three characters share them.
use super::*;
use crate::games::GamePaths;
use std::sync::{Arc, Mutex};
use std::time::Instant;

struct Gone(PathBuf);
impl Drop for Gone { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

#[test]
#[ignore = "takes a minute; run it to measure"]
fn speed_with_a_thousand_mods() {
    let root = std::env::temp_dir().join(format!("gachamod-test-speed-{}", std::process::id()));
    let _gone = Gone(root.clone());
    let mods = root.join("ZZMI").join("Mods");
    let names = ["Ellen Joe", "Hoshimi Miyabi", "Jane Doe"];
    let mut png = Vec::new();
    image::RgbImage::from_fn(960, 540, |x, y| image::Rgb([(x % 256) as u8, (y % 256) as u8, ((x * y) % 251) as u8]))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    for i in 0..1000 {
        let who = names[i % 3];
        let addon = if i % 40 == 0 { " hair recolor" } else { "" };
        let d = mods.join(who).join(format!("{}{who} outfit {}{addon}", if i % 5 == 0 { "" } else { "DISABLED " }, if i % 40 == 0 { i + 1 } else { i }));
        fs::create_dir_all(&d).unwrap();
        let mut ini = String::from("[Constants]\nglobal persist $swap = 0\n[KeySwap]\nkey = VK_RIGHT\ntype = cycle\n$swap = 0,1,2\n");
        for k in 0..40 { ini.push_str(&format!("[TextureOverride{k}]\nhash = {:08x}\nmatch_first_index = {k}\nib = ResourceIB{k}\n[ResourceIB{k}]\ntype = Buffer\nfilename = part{k}.ib\n", i * 40 + k)); }
        fs::write(d.join("mod.ini"), ini).unwrap();
        fs::write(d.join("body.buf"), vec![0u8; 4096]).unwrap();
        fs::write(d.join("preview.png"), &png).unwrap();
    }
    fs::create_dir_all(root.join("data")).unwrap();
    let db = Db::open(&root.join("data").join("test.db")).unwrap();
    games::save_paths(&db, "zzz", &GamePaths {
        importer_dir: Some(root.join("ZZMI").to_string_lossy().into_owned()),
        mods_dir: Some(mods.to_string_lossy().into_owned()),
        ..Default::default()
    }).unwrap();
    characters_sync(&db, "zzz", &names.map(|n| CharacterRef { name: n.into(), ..Default::default() })).unwrap();
    let db: Shared = Arc::new(Mutex::new(db));

    let show = |what: &str, first: f64, rest: f64| println!("{what:<44} first {first:>8.1} ms   then {rest:>8.1} ms");
    let time = |what: &str, f: &mut dyn FnMut()| {
        let mut all: Vec<f64> = (0..6).map(|_| { let t = Instant::now(); f(); t.elapsed().as_secs_f64() * 1000.0 }).collect();
        let first = all.remove(0);
        all.sort_by(f64::total_cmp);
        show(what, first, all[2]);
    };
    time("scan the Mods folder", &mut || { assert_eq!(scan(&db, "zzz").unwrap().len(), 1000); });
    let list_now = list(&db.lock().unwrap(), "zzz").unwrap();
    let ids: Vec<String> = list_now.iter().map(|m| m.id.clone()).collect();
    let one = &list_now[500];
    let d = db.lock().unwrap();
    let mine = profiles::list(&d, "zzz").unwrap();
    time("list the library", &mut || { assert_eq!(list(&d, "zzz").unwrap().len(), 1000); });
    time("list the library, as JSON for the page", &mut || { assert!(serde_json::to_string(&list(&d, "zzz").unwrap()).unwrap().len() > 1000); });
    time("one mod", &mut || { get(&d, "zzz", &one.id).unwrap(); });
    time("one mod's parts", &mut || { parts(&d, "zzz", &one.id).unwrap(); });
    time("one mod's keys", &mut || { crate::keys::list(&d, "zzz", &one.id).unwrap(); });
    time("mods that overlap one mod", &mut || { overlapping(&d, "zzz", &ids[..1], &ids[1..]).unwrap(); });
    time("sub-mod suggestions", &mut || { crate::nesting::suggest_parents(&d, "zzz").unwrap(); });
    time("characters", &mut || { characters(&d, "zzz").unwrap(); });
    time("profiles", &mut || { profiles::list(&d, "zzz").unwrap(); });
    if let Some(p) = mine.first() { time("a profile's mods", &mut || { profiles::members(&d, p.id).unwrap(); }); }
    time("games", &mut || { games::list(&d).unwrap(); });
    time("live switching", &mut || { let _ = crate::live::info(&d, "zzz"); });
    time("in-game key list", &mut || { let _ = crate::keylist::list(&d, "zzz"); });
    time("launch: kick check", &mut || { let _ = launch::kick_check(&d, "zzz", false); });
    time("trash", &mut || { trash_list(&d, "zzz").unwrap(); });
    time("archive", &mut || { archive_list(&d, None).unwrap(); });
    time("clean up", &mut || { let _ = crate::storage::cleanup::candidates(&d, Some("zzz"), 30, true); });
    time("turn a mod on and off", &mut || {
        set_enabled_with(&d, "zzz", std::slice::from_ref(&one.id), true, None).unwrap();
        set_enabled_with(&d, "zzz", std::slice::from_ref(&one.id), false, None).unwrap();
    });
    let thumbs = root.join("thumbs");
    let t = Instant::now();
    let previews: Vec<&str> = list_now.iter().filter_map(|m| m.preview.as_deref()).take(24).collect();
    for p in &previews { previews::thumb_now(&thumbs, p); }
    show("24 thumbnails made, one at a time", t.elapsed().as_secs_f64() * 1000.0, 0.0);
    time("24 thumbnails found", &mut || { for p in &previews { previews::thumb_now(&thumbs, p); } });
}
