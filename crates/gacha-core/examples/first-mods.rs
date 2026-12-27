//! What scripts/first-mods.mjs asks of the core: installs each file of a list into a made-up game the way the download queue does, and
//! prints one JSON line per file with what a player would see of it. Nothing outside `folder` is written and nothing in an archive is run.
//! Owner: BROWSE area.
//!
//! `cargo run -q -p gacha-core --example first-mods -- <folder> <list.json>`, the list being `[{ game, mod, file, meta, loader }]`
use gacha_core::{db::Db, fixes, games, ini, install, library};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [folder, list] = args.as_slice() else { eprintln!("usage: first-mods <folder> <list.json>"); std::process::exit(2) };
    let list: Vec<Value> = serde_json::from_slice(&std::fs::read(list).expect("the list")).expect("the list");
    for (n, one) in list.iter().enumerate() {
        let root = PathBuf::from(folder).join(format!("game-{n}"));
        let said = check(&root, one).unwrap_or_else(|e| json!({ "error": e.to_string() }));
        println!("{}", json!({ "game": one["game"], "mod": one["mod"], "said": said }));
        let _ = std::fs::remove_dir_all(&root);
    }
}

fn check(root: &Path, one: &Value) -> gacha_core::Result<Value> {
    let game = one["game"].as_str().unwrap_or_default();
    let def = games::def(game).ok_or_else(|| gacha_core::Error::Invalid(format!("no game {game}")))?;
    let (data, dir) = (root.join("data"), root.join("game"));
    let exe = def.exe_names[0].split('\\').fold(dir.clone(), |d, p| d.join(p));
    std::fs::create_dir_all(exe.parent().unwrap_or(&dir))?;
    std::fs::write(exe, "")?;
    // an Unreal game has a project folder its mods go in, the others a loader
    let mut paths = games::GamePaths { game_dir: Some(dir.to_string_lossy().into()), ..Default::default() };
    if def.paks() {
        std::fs::create_dir_all(def.folder_children[0].split('\\').fold(dir.clone(), |d, p| d.join(p)).join("Content").join("Paks"))?;
        paths.mods_dir = Some(root.join("Mods").to_string_lossy().into());
        std::fs::create_dir_all(root.join("Mods"))?;
    } else {
        let loader = root.join("loader");
        // what mods use of it (its Core) counts as there, as after "Set up"
        if let Some(zip) = one["loader"].as_str() { gacha_core::archive::extract(Path::new(zip), &loader)?; }
        std::fs::create_dir_all(loader.join("Mods"))?;
        if !loader.join("d3dx.ini").is_file() { std::fs::write(loader.join("d3dx.ini"), "[Loader]\n")?; }
        paths.importer_dir = Some(loader.to_string_lossy().into());
        paths.mods_dir = Some(loader.join("Mods").to_string_lossy().into());
    }
    std::fs::create_dir_all(&data)?;
    let db = Db::memory()?;
    games::save_paths(&db, game, &paths)?;
    let db = Arc::new(Mutex::new(db));

    let meta: install::InstallMeta = serde_json::from_value(one["meta"].clone())?;
    let staging = install::stage_with(&data, Path::new(one["file"].as_str().unwrap_or_default()), &meta.passwords)?;
    let holds = install::holds(&db, game, &staging, &meta);
    let o = install::place_all(&db, &data, game, &staging, &meta)?;
    let ids: Vec<String> = o.installed.iter().map(|m| m.id.clone()).collect();
    let d = db.lock().unwrap();
    if !ids.is_empty() { library::set_enabled(&d, game, &ids[..1], true)?; }
    let problems: Vec<Value> = ini::lint(&d, game)?.iter().flat_map(|m| m.problems.iter().map(|p| json!({ "kind": p.kind, "severity": p.severity, "detail": p.detail }))).collect();
    drop(d);
    Ok(json!({
        "holds": format!("{holds:?}"),
        "installed": o.installed.iter().map(|m| json!({ "name": m.name, "character": m.character, "path": m.rel_path })).collect::<Vec<_>>(),
        "asks": o.needs_choice.map(|c| c.into_iter().map(|c| c.label).collect::<Vec<_>>()),
        "notes": o.notes, "elsewhere": o.elsewhere,
        "problems": problems,
        "health": fixes::health(&db, game)?,
    }))
}
