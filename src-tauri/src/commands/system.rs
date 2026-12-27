//! Games, XXMI, launching, dev tools and Windows integration commands. Owner: SYSTEM area.
//! The database is locked only for reads and writes; disk scans, registry reads and file deletes run without it.
use crate::pace::Teller;
use crate::state::{blocking, blocking_job, AppState};
use gacha_core::db::Shared;
use gacha_core::devtools::{self, DevStatus};
use gacha_core::games::{self, GamePaths};
use gacha_core::launch::{self, LaunchConfig};
use gacha_core::model::GameState;
use gacha_core::patches;
use gacha_core::platform::{self, Integration};
use gacha_core::xxmi::{self, XxmiStatus};
use gacha_core::{Error, Result};
use tauri::State;

#[track_caller]
fn lock(db: &Shared) -> Result<gacha_core::db::Guard<'_>> {
    db.lock().map_err(|_| Error::Invalid("The app's database stopped responding. Restart gachamod".into()))
}

fn xxmi_root(db: &Shared) -> Result<Option<String>> { Ok(lock(db)?.setting("xxmi.root")?.filter(|s| !s.is_empty())) }

fn importer(db: &Shared, game: &str) -> Result<std::path::PathBuf> { games::importer_dir(&*lock(db)?, game) }

#[tauri::command]
pub async fn games_list(st: State<'_, AppState>) -> Result<Vec<GameState>> {
    let db = st.db.clone();
    blocking(move || games::list(&*lock(&db)?)).await
}

#[tauri::command]
pub async fn games_detect(st: State<'_, AppState>) -> Result<Vec<GameState>> {
    let db = st.db.clone();
    blocking(move || {
        let root = xxmi_root(&db)?;
        let found = games::discover(root.as_deref());
        let d = lock(&db)?;
        games::apply(&d, &found)?;
        games::list(&d)
    }).await
}

/// What a look at GitHub brought, and the games when one of them changed.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PatchNews { #[serde(flatten)] news: patches::News, list: Option<Vec<GameState>> }

/// Look on GitHub for what game updates changed and for games that came out (gacha-core patches.rs). Asks nothing when the last look was
/// a short while ago, unless a game was updated since or the player asked (`force`).
#[tauri::command]
pub async fn patches_refresh(st: State<'_, AppState>, force: bool) -> Result<PatchNews> {
    let db = st.db.clone();
    let Some(ask) = blocking(move || patches::due(&*lock(&db)?, force)).await? else {
        let db = st.db.clone();
        return blocking(move || Ok(PatchNews { news: patches::News { at: patches::last(&*lock(&db)?), ..Default::default() }, list: None })).await;
    };
    let answers = patches::fetch(&st.http, &ask).await;
    let db = st.db.clone();
    blocking(move || {
        let news = patches::take(&*lock(&db)?, ask, answers)?;
        if !news.games { return Ok(PatchNews { news, list: None }); }
        // a game that just got an XXMI importer finds its loader folder
        let root = xxmi_root(&db)?;
        let found = games::discover(root.as_deref());
        games::apply(&*lock(&db)?, &found)?;
        let list = games::list(&*lock(&db)?)?;
        Ok(PatchNews { news, list: Some(list) })
    }).await
}

/// Characters and outfits that came from GitHub after this version, by game: the window has its own copy of the built-in ones.
#[tauri::command]
pub async fn patches_characters() -> Result<std::collections::BTreeMap<String, gacha_core::remote_characters::Added>> { blocking(|| Ok(gacha_core::remote_characters::added())).await }

#[tauri::command]
pub async fn game_set_paths(st: State<'_, AppState>, game: String, paths: GamePaths) -> Result<Vec<GameState>> {
    let db = st.db.clone();
    blocking(move || { let d = lock(&db)?; games::save_paths(&d, &game, &paths)?; games::list(&d) }).await
}

/// A game's shortcut, exe or folder dropped on gachamod: the games it leads to are saved with their folders.
#[tauri::command]
pub async fn games_adopt(st: State<'_, AppState>, path: String) -> Result<Adopted> {
    let db = st.db.clone();
    blocking(move || {
        let d = lock(&db)?;
        let found = games::adopt(&d, std::path::Path::new(&path))?.into_iter().map(String::from).collect();
        Ok(Adopted { found, games: games::list(&d)? })
    }).await
}

/// The games a dropped file led to, and every game after.
#[derive(serde::Serialize)]
pub struct Adopted { found: Vec<String>, games: Vec<GameState> }

#[tauri::command]
pub async fn game_set_shown(st: State<'_, AppState>, game: String, shown: bool) -> Result<Vec<GameState>> {
    let db = st.db.clone();
    blocking(move || { let d = lock(&db)?; games::set_shown(&d, &game, shown)?; games::list(&d) }).await
}

#[tauri::command]
pub async fn xxmi_status(st: State<'_, AppState>) -> Result<XxmiStatus> {
    let db = st.db.clone();
    blocking(move || { let root = xxmi_root(&db)?; xxmi::status(root.as_deref()) }).await
}

static SETTING_UP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// One click: install XXMI Launcher and the mod loader of each game asked for (with none asked, every XXMI game found
/// on this PC), then look for games again. Steps arrive as "xxmi-setup" events (xxmi_setup::SetupProgress).
#[tauri::command]
pub async fn xxmi_install(app: tauri::AppHandle, st: State<'_, AppState>, games: Option<Vec<String>>) -> Result<Vec<GameState>> {
    use std::sync::atomic::Ordering;
    if SETTING_UP.swap(true, Ordering::SeqCst) {
        return Err(Error::Conflict("gachamod is already installing the mod loaders".into()));
    }
    let r = install_loaders(&app, &st, games).await;
    SETTING_UP.store(false, Ordering::SeqCst);
    r
}

async fn install_loaders(app: &tauri::AppHandle, st: &AppState, want: Option<Vec<String>>) -> Result<Vec<GameState>> {
    use gacha_core::xxmi_setup::{self, SetupProgress, Target};
    let db = st.db.clone();
    let root = xxmi_root(&db)?;
    let r = root.clone();
    let found = blocking(move || Ok(games::discover(r.as_deref()))).await?;
    let saved = games::list(&*lock(&db)?)?;
    let targets: Vec<Target> = games::GAMES.iter().filter(|g| g.xxmi).filter_map(|g| {
        let dir = found.iter().find(|f| f.game == g.id).and_then(|f| f.game_dir.clone())
            .or_else(|| saved.iter().find(|s| s.id == g.id).and_then(|s| s.game_dir.clone()).map(std::path::PathBuf::from).filter(|p| p.is_dir()));
        let asked = match &want { Some(ids) if !ids.is_empty() => ids.iter().any(|i| i == g.id), _ => dir.is_some() };
        asked.then(|| Target { code: g.importer.to_string(), game_dir: dir })
    }).collect();
    let to = Teller::new(app, "xxmi-setup");
    let mut tell = |p: SetupProgress| to.tell(&p.step, p.total == Some(p.done), &p);
    xxmi_setup::install(&st.http, &st.data_dir, root.as_deref(), &targets, &mut tell).await?;
    blocking(move || {
        let found = games::discover(root.as_deref());
        let d = lock(&db)?;
        games::apply(&d, &found)?;
        games::list(&d)
    }).await
}

/// What an uninstall left: the games after, and the Mods folders it kept.
#[derive(serde::Serialize)]
pub struct XxmiRemoved { games: Vec<GameState>, kept: Vec<String> }

/// Uninstall the mod loaders of `games` (none given: XXMI Launcher and every loader). Files go to the Recycle Bin and
/// each Mods folder stays. Then the games forget those loaders and are looked for again.
#[tauri::command]
pub async fn xxmi_uninstall(st: State<'_, AppState>, games: Option<Vec<String>>) -> Result<XxmiRemoved> {
    if SETTING_UP.load(std::sync::atomic::Ordering::SeqCst) {
        return Err(Error::Conflict("gachamod is installing the mod loaders. Wait for it to finish".into()));
    }
    let db = st.db.clone();
    blocking_job("xxmi_uninstall", move || {
        let root = xxmi_root(&db)?;
        let ids: Vec<&str> = match &games {
            Some(g) if !g.is_empty() => games::GAMES.iter().filter(|d| d.xxmi && g.iter().any(|x| x == d.id)).map(|d| d.id).collect(),
            _ => games::GAMES.iter().filter(|d| d.xxmi).map(|d| d.id).collect(),
        };
        let codes: Vec<String> = match &games {
            Some(g) if !g.is_empty() => ids.iter().filter_map(|i| games::def(i)).map(|d| d.importer.to_string()).collect(),
            _ => Vec::new(),
        };
        // what its mods put into the game's own folder goes with it
        for id in &ids {
            if gacha_core::placed::leave_game(&db, id)? > 0 { return Err(Error::Conflict(format!("Close {} first", games::def(id).map_or("the game", |g| g.name)))); }
        }
        let kept = gacha_core::xxmi_setup::uninstall(root.as_deref(), &codes)?;
        let found = games::discover(root.as_deref());
        let d = lock(&db)?;
        for id in &ids {
            if games::paths(&d, id)?.via_xxmi { games::forget_loader(&d, id)?; }
        }
        games::apply(&d, &found)?;
        Ok(XxmiRemoved { games: games::list(&d)?, kept: kept.into_iter().map(|p| p.to_string_lossy().into_owned()).collect() })
    }).await
}

/// Take everything gachamod put into a game out again and forget where it is. Its mods stay (Silver Palace, Neverness).
#[tauri::command]
pub async fn game_disconnect(st: State<'_, AppState>, game: String) -> Result<Vec<GameState>> {
    let db = st.db.clone();
    blocking_job("game_disconnect", move || { gacha_core::reset::disconnect(&db, &game)?; games::list(&*lock(&db)?) }).await
}

/// Start over at the next start (gacha_core::reset). The window clears its own storage, then calls app_relaunch.
#[tauri::command]
pub async fn app_reset(st: State<'_, AppState>) -> Result<()> {
    let (data, db) = (st.data_dir.clone(), st.db.clone());
    blocking(move || { gacha_core::reset::leave_games(&db)?; gacha_core::reset::request(&data) }).await
}

/// The games picked in a fresh install's setup (`{"games":["zzz","gi"]}`, src-setup games.rs), read once: the note
/// is removed. Before the first start is done, two or more picks become the sidebar: those games are shown and the
/// rest hidden (still set up and searchable, back from Settings, Games). One pick is left to the window, which turns
/// on one-game mode for it.
#[tauri::command]
pub async fn setup_games(st: State<'_, AppState>) -> Result<Vec<String>> {
    let file = st.data_dir.join("setup-game.json");
    let db = st.db.clone();
    blocking(move || {
        let Ok(text) = std::fs::read_to_string(&file) else { return Ok(vec![]) };
        let _ = std::fs::remove_file(&file);
        let v: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap_or_default();
        let picked: Vec<String> = v["games"].as_array().into_iter().flatten().filter_map(|g| g.as_str())
            .filter(|g| games::def(g).is_some()).map(String::from).collect();
        if picked.len() > 1 {
            let d = lock(&db)?;
            if d.setting("onboarded")?.as_deref() != Some("1") {
                for g in games::all() { games::set_shown(&d, g.id, picked.iter().any(|p| p == g.id))?; }
            }
        }
        Ok(picked)
    }).await
}

/// The language picked in gachamod setup (src-setup leaves setup-lang.json), read once at start into the Language
/// setting, which the window takes when it opens (boot.tsx).
pub fn adopt_setup_lang(st: &AppState) {
    let file = st.data_dir.join("setup-lang.json");
    let Ok(text) = std::fs::read_to_string(&file) else { return };
    let _ = std::fs::remove_file(&file);
    let v: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap_or_default();
    let Some(lang) = v["lang"].as_str().filter(|l| matches!(*l, "auto" | "en" | "zh-CN" | "zh-TW" | "ja" | "ko" | "es" | "pt-BR" | "ru")) else { return };
    if let Ok(db) = st.db.lock() { let _ = db.set_setting("ui.lang", lang); }
}

/// Close gachamod and open it again.
#[tauri::command]
pub fn app_relaunch(app: tauri::AppHandle) {
    gacha_core::logs::quitting();
    app.restart();
}

#[tauri::command]
pub async fn xxmi_open(st: State<'_, AppState>) -> Result<()> {
    let db = st.db.clone();
    blocking(move || { let root = xxmi_root(&db)?; xxmi::open(root.as_deref()) }).await
}

#[tauri::command]
pub async fn launch_config_get(st: State<'_, AppState>, game: String) -> Result<LaunchConfig> {
    let db = st.db.clone();
    blocking(move || launch::config(&*lock(&db)?, &game)).await
}

#[tauri::command]
pub async fn launch_config_set(st: State<'_, AppState>, game: String, config: LaunchConfig) -> Result<LaunchConfig> {
    let db = st.db.clone();
    blocking(move || launch::set_config(&*lock(&db)?, &game, &config)).await
}

/// Turn XXMI's Unsafe Mode off for a game (turning it on needs XXMI Launcher, which signs it).
#[tauri::command]
pub async fn launch_unsafe_off(st: State<'_, AppState>, game: String) -> Result<LaunchConfig> {
    let db = st.db.clone();
    blocking(move || launch::unsafe_off(&*lock(&db)?, &game)).await
}

#[tauri::command]
pub async fn game_launch(app: tauri::AppHandle, st: State<'_, AppState>, game: String, vanilla: bool) -> Result<Option<String>> {
    let mine = launch::stop::Start::of(&game);
    // a cancel is answered at once: a download on the way is dropped, and what waits in a thread of its own sees it there
    let given_up = async { while !mine.given_up() { tokio::time::sleep(std::time::Duration::from_millis(100)).await; } };
    tokio::select! {
        biased;
        _ = given_up => Ok(None),
        went = start_game(app, st, game, vanilla, mine.clone()) => went,
    }
}

async fn start_game(app: tauri::AppHandle, st: State<'_, AppState>, game: String, vanilla: bool, mine: launch::stop::Start) -> Result<Option<String>> {
    let db = st.db.clone();
    // gachamod's loader for .pak mods: an antivirus may have taken its files since
    let own_loader = !vanilla && { let d = lock(&db)?; gacha_core::paks::own_loader(&d, &game) };
    if own_loader && !gacha_core::paks::sigcheck::here(&st.data_dir) { gacha_core::paks::sigcheck::get(&st.http, &st.data_dir, |_, _| {}).await?; }
    // the same for Anomaly, and without it the mods load as they do when it is off
    if !vanilla && { let d = lock(&db)?; gacha_core::paks::anomaly::on(&d, &game) && gacha_core::paks::switches(&d, &game) } {
        if let Err(e) = gacha_core::paks::anomaly::get(&st.http, &st.data_dir, |_, _| {}).await { gacha_core::logs::warn(format!("couldn't load Anomaly again: {e}")); }
    }
    // and for the loaders of mods with a program. Without them the game starts all the same, only those mods aren't in it
    if !vanilla { if let Err(e) = gacha_core::paks::code::get(&st.http, &st.data_dir, &gacha_core::paks::code::state(&game).missing, |_, _| {}).await { gacha_core::logs::warn(format!("a loader for programs: {e}")); } }
    // the same for Silverium: gachamod's build of its runtime may be there by now
    if !vanilla && { let d = lock(&db)?; gacha_core::paks::silverium::on(&d, &game) } {
        if let Err(e) = gacha_core::paks::silverium::get(&st.http, &st.data_dir, |_, _| {}).await { gacha_core::logs::warn(format!("couldn't load Silverium again: {e}")); }
    }
    // the same for ReShade and OptiScaler, and a file that isn't the checked one anymore is loaded again
    let (reshade, opti) = { let d = lock(&db)?; (!vanilla && gacha_core::reshade::reshade_on(&d, &game), !vanilla && gacha_core::reshade::opti_on(&d, &game)) };
    if reshade { gacha_core::reshade::get_reshade(&st.http, &st.data_dir, |_, _| {}).await?; }
    if opti { gacha_core::reshade::get_opti(&st.http, &st.data_dir, |_, _| {}).await?; }
    // game-state events come from devtools::watch, which checks processes every 3 seconds. The database lock is let go
    // while the game starts: that can wait on an admin prompt, or on Steam closing, starting and signing in.
    blocking(move || {
        if mine.given_up() { return Ok(None); }
        // it may have been installed since gachamod last looked
        if launch::game_missing(&*lock(&db)?, &game, vanilla)? {
            let root = lock(&db)?.setting("xxmi.root")?.filter(|s| !s.is_empty());
            let found = gacha_core::games::discover(root.as_deref());
            let db = lock(&db)?;
            gacha_core::games::apply(&db, &found)?;
            if launch::game_missing(&db, &game, vanilla)? { return Err(launch::missing_error(&game)); }
        }
        // a game that loads its mods by itself: the ones that are on have to be in its folder before it starts, and with them
        // its switcher's files when that is on (gacha_core::paks)
        let keep = match gacha_core::paks::before_start(&db, &game, !vanilla) {
            Err(e) if gacha_core::paks::without_switcher(&db, &game) => {
                let other = e.parts().filter(|(text, _)| text.starts_with("Another mod loader"));
                crate::background::say(&app, match other {
                    Some((text, folder)) => serde_json::json!({ "text": text, "bad": true, "news": { "game": game, "about": "other-loader", "detail": folder } }),
                    None => serde_json::json!({ "text": e.to_string(), "bad": true }),
                });
                gacha_core::paks::before_start(&db, &game, !vanilla)?
            }
            r => r?,
        };
        let own_loader = !vanilla && gacha_core::paks::own_loader(&*lock(&db)?, &game);
        gacha_core::placed::before_start(&db, &game, !vanilla);
        let filters = gacha_core::reshade::before_start(&db, &game, !vanilla)?;
        gacha_core::paks::sync(&db, &game, !vanilla)?;
        let programs = gacha_core::paks::code_keeper(&db, &game, !vanilla);
        let plan = launch::plan(&*lock(&db)?, &game, vanilla)?;
        let at = std::time::SystemTime::now();
        let Some(started) = launch::start(plan.clone(), &mine)? else { return Ok(None) };
        launch::loaded::note_start(&*lock(&db)?, &game, vanilla, at);
        if own_loader {
            let (app, db, game) = (app.clone(), db.clone(), game.clone());
            std::thread::spawn(move || if let Some(text) = gacha_core::paks::loader_came_up(&db, &game) { crate::background::say(&app, serde_json::json!({ "text": text, "bad": true })); });
        }
        if programs.is_some() {
            let (app, db, game) = (app.clone(), db.clone(), game.clone());
            std::thread::spawn(move || if let Some(text) = gacha_core::paks::scripts_came_up(&db, &game) { crate::background::say(&app, serde_json::json!({ "text": text, "bad": true })); });
        }
        if launch::presses_launcher(&game, &plan) {
            use tauri::Emitter;
            let tell = move |app: &tauri::AppHandle, game: &str, step: &str, percent: Option<u8>| { let _ = app.emit("game-launcher", serde_json::json!({ "game": game, "step": step, "percent": percent })); };
            tell(&app, &game, "opened", None);
            let who = game.clone();
            launch::press::until_it_runs(mine, move || { if let Some(k) = &keep { k.look(); } if let Some(k) = &filters { k.look(); } if let Some(k) = &programs { k.look(); } }, move |s| {
                use launch::press::Step;
                match s {
                    Step::Updating(p) => tell(&app, &who, "updating", p),
                    Step::NeedsYou => tell(&app, &who, "needs-you", None),
                    Step::Closed => tell(&app, &who, "closed", None),
                    Step::Stopped => tell(&app, &who, "stopped", None),
                    Step::Started => tell(&app, &who, "started", None),
                }
            });
        }
        Ok(launch::plan_note(&*lock(&db)?, &game, &plan, vanilla, started))
    }).await
}

/// End a game at once: one that hangs, or that left its process behind.
#[tauri::command]
pub async fn game_stop(game: String) -> Result<()> { blocking(move || launch::stop::stop(&game)).await }

/// Ask a game to close, as the X of its window does. False when it's still there after a while.
#[tauri::command]
pub async fn game_close(game: String) -> Result<bool> { blocking(move || launch::stop::close(&game)).await }

/// Give up a start: no game comes of it, and one that came up already is closed.
#[tauri::command]
pub async fn game_cancel(game: String) -> Result<()> { blocking(move || launch::stop::cancel(&game)).await }


/// ReShade and OptiScaler for a game: what is on, its presets, and how far XXMI's own list is.
#[tauri::command]
pub async fn graphics_status(st: State<'_, AppState>, game: String) -> Result<gacha_core::reshade::Status> {
    let db = st.db.clone();
    blocking(move || gacha_core::reshade::status(&db, &game)).await
}

/// Turn "reshade" or "optiscaler" on or off for a game. On: its files are loaded first if they aren't here, with
/// "graphics-progress" {part}.
#[tauri::command]
pub async fn graphics_set(app: tauri::AppHandle, st: State<'_, AppState>, game: String, what: String, on: bool) -> Result<gacha_core::reshade::Status> {
    let to = Teller::new(&app, "graphics-progress");
    let tell = |done, all| to.part(done, all);
    if on { match what.as_str() { "reshade" => { gacha_core::reshade::get_reshade(&st.http, &st.data_dir, tell).await?; gacha_core::reshade::first_packs(&st.http, &st.data_dir).await; } _ => gacha_core::reshade::get_opti(&st.http, &st.data_dir, tell).await? } }
    let db = st.db.clone();
    blocking(move || gacha_core::reshade::set(&db, &game, &what, on)).await
}

/// The effects ReShade's own installer offers.
#[tauri::command]
pub async fn graphics_packs(st: State<'_, AppState>) -> Result<Vec<gacha_core::reshade::Pack>> { gacha_core::reshade::packs(&st.http, &st.data_dir).await }

/// Load a pack of effects, or take it out.
#[tauri::command]
pub async fn graphics_pack(app: tauri::AppHandle, st: State<'_, AppState>, id: String, on: bool) -> Result<()> {
    let to = Teller::new(&app, "graphics-progress");
    if on { return gacha_core::reshade::get_pack(&st.http, &st.data_dir, &id, |done, all| to.part(done, all)).await; }
    let data = st.data_dir.clone();
    blocking(move || gacha_core::reshade::drop_pack(&data, &id)).await
}

/// Use one of a game's presets, or bring one in from a file (`file`) and use it. Its name.
#[tauri::command]
pub async fn graphics_preset(st: State<'_, AppState>, game: String, name: Option<String>, file: Option<String>) -> Result<String> {
    let data = st.data_dir.clone();
    blocking(move || match (name, file) {
        (_, Some(f)) => gacha_core::reshade::add_preset(&data, &game, std::path::Path::new(&f)),
        (Some(n), _) => gacha_core::reshade::use_preset(&data, &game, &n).map(|()| n),
        _ => Err(Error::Invalid("Pick a preset first".into())),
    }).await
}

/// How skin switching in the running game stands: Silverium in Silver Palace, Anomaly in Neverness to Everness.
#[tauri::command]
pub async fn switcher_status(st: State<'_, AppState>, game: String) -> Result<gacha_core::paks::SwitcherStatus> {
    let db = st.db.clone();
    blocking(move || gacha_core::paks::switcher_status(&db, &game)).await
}

/// Wait until the running game shows every change to its mods so far, with how far it is as this command's progress. What went wrong with
/// them. At once when the game doesn't switch while it runs.
#[tauri::command]
pub async fn switcher_shown(game: String) -> Result<Option<String>> {
    blocking_job("switcher_shown", move || Ok(gacha_core::paks::shown(&game, std::time::Duration::from_secs(60)))).await
}

/// Turn it on or off. On: its files are loaded first if they aren't here, with "switcher-progress" {part}.
#[tauri::command]
pub async fn switcher_set(app: tauri::AppHandle, st: State<'_, AppState>, game: String, on: bool) -> Result<gacha_core::paks::SwitcherStatus> {
    let to = Teller::new(&app, "switcher-progress");
    let tell = |done: u64, all: u64| to.part(done, all);
    match (on, game.as_str()) {
        (true, "sp") => gacha_core::paks::silverium::get(&st.http, &st.data_dir, tell).await?,
        (true, "nte") => gacha_core::paks::anomaly::get(&st.http, &st.data_dir, tell).await?,
        _ => {}
    }
    let db = st.db.clone();
    let now = blocking(move || gacha_core::paks::set_switcher(&db, &game, on)).await?;
    // the skin menu's key works in this game from now on, or no more
    super::ingame::menu_key(&app);
    Ok(now)
}

/// Mods of a game that bring a program: which wait for the player's yes to a loader, and which can't go in and why.
#[tauri::command]
pub async fn code_state(game: String) -> Result<gacha_core::paks::code::State> { Ok(gacha_core::paks::code::state(&game)) }

/// Set up the loaders for them, or take those out. On: files that aren't here are loaded first, with "pak-loader-progress" {part}.
#[tauri::command]
pub async fn code_set(app: tauri::AppHandle, st: State<'_, AppState>, game: String, on: bool) -> Result<()> {
    if on {
        let needs = gacha_core::paks::code::state(&game).needs;
        let to = Teller::new(&app, "pak-loader-progress");
        gacha_core::paks::code::get(&st.http, &st.data_dir, &needs, |done, all| to.part(done, all)).await?;
    }
    let db = st.db.clone();
    blocking(move || gacha_core::paks::code::set(&db, &game, on)).await
}

/// The player knows this mod's program, though gachamod didn't bring it.
#[tauri::command]
pub async fn code_mine(st: State<'_, AppState>, game: String, id: String) -> Result<()> {
    let db = st.db.clone();
    blocking(move || gacha_core::paks::code::mine(&db, &game, &id)).await
}

/// Of mods that bring the same file, put this one's into the game.
#[tauri::command]
pub async fn code_prefer(st: State<'_, AppState>, game: String, id: String) -> Result<()> {
    let db = st.db.clone();
    blocking(move || gacha_core::paks::code::prefer(&db, &game, &id)).await
}

/// The settings of the programs a mod brings, as they are now (paks/code/settings.rs).
#[tauri::command]
pub async fn code_settings(st: State<'_, AppState>, game: String, id: String) -> Result<Vec<gacha_core::paks::code::settings::Ini>> {
    let db = st.db.clone();
    blocking(move || gacha_core::paks::code::settings::read(&db, &game, &id)).await
}

/// Change some of them in one of the mod's inis, and get them all back.
#[tauri::command]
pub async fn code_settings_set(st: State<'_, AppState>, game: String, id: String, file: String, values: Vec<gacha_core::paks::code::settings::Value>) -> Result<Vec<gacha_core::paks::code::settings::Ini>> {
    let db = st.db.clone();
    blocking(move || gacha_core::paks::code::settings::set(&db, &game, &id, &file, &values)).await
}

/// Set up gachamod's mod loader for a game with .pak mods that needs one, or take it out. On: its files are loaded first if they
/// aren't here, with "pak-loader-progress" {part}.
#[tauri::command]
pub async fn pak_loader_set(app: tauri::AppHandle, st: State<'_, AppState>, game: String, on: bool) -> Result<Vec<GameState>> {
    let to = Teller::new(&app, "pak-loader-progress");
    if on { gacha_core::paks::sigcheck::get(&st.http, &st.data_dir, |done, all| to.part(done, all)).await?; }
    let db = st.db.clone();
    blocking(move || { gacha_core::paks::set_loader(&db, &game, on)?; games::list(&*lock(&db)?) }).await
}

/// Whether Genshin Impact may close with "Illegal tool detected" (only reads files).
#[tauri::command]
pub async fn game_kick_check(st: State<'_, AppState>, game: String, vanilla: bool) -> Result<launch::KickCheck> {
    let db = st.db.clone();
    blocking(move || launch::kick_check(&*lock(&db)?, &game, vanilla)).await
}

#[tauri::command]
pub async fn dev_status(st: State<'_, AppState>, game: String) -> Result<DevStatus> {
    let db = st.db.clone();
    blocking(move || devtools::status_in(&importer(&db, &game)?)).await
}

#[tauri::command]
pub async fn dev_log_tail(st: State<'_, AppState>, game: String, lines: usize) -> Result<String> {
    let db = st.db.clone();
    blocking(move || devtools::log_tail_in(&importer(&db, &game)?, lines)).await
}

#[tauri::command]
pub async fn dev_clear_shader_cache(st: State<'_, AppState>, game: String) -> Result<u64> {
    let db = st.db.clone();
    blocking_job("dev_clear_shader_cache", move || devtools::clear_shader_cache_in(&importer(&db, &game)?, &game)).await
}

#[tauri::command]
pub async fn dev_clear_frame_dumps(st: State<'_, AppState>, game: String) -> Result<u64> {
    let db = st.db.clone();
    blocking_job("dev_clear_frame_dumps", move || devtools::clear_frame_dumps_in(&importer(&db, &game)?)).await
}

/// "Reload mods in game": brings the game forward and loads the changes waiting for it.
#[tauri::command]
pub async fn dev_reload(st: State<'_, AppState>, game: String) -> Result<()> {
    let db = st.db.clone();
    blocking(move || devtools::reload_in_game(&db, &game)).await
}

/// The running games with changes they haven't loaded yet.
#[tauri::command]
pub async fn dev_reload_waiting() -> Result<Vec<String>> {
    blocking(|| Ok(devtools::waiting_games())).await
}

#[tauri::command]
pub async fn dev_wipe_user_config(st: State<'_, AppState>, game: String) -> Result<bool> {
    let db = st.db.clone();
    blocking(move || devtools::wipe_user_config_in(&importer(&db, &game)?, &game)).await
}

#[tauri::command]
pub async fn dev_unwipe_user_config(st: State<'_, AppState>, game: String) -> Result<()> {
    let db = st.db.clone();
    blocking(move || devtools::unwipe_user_config_in(&importer(&db, &game)?, &game)).await
}

#[tauri::command]
pub async fn integrations_get() -> Result<Vec<Integration>> {
    blocking(|| platform::integrations(&std::env::current_exe()?)).await
}

/// Turn the gachamod link handler or the .gmod file type on or off, and remember it for the next start.
#[tauri::command]
pub async fn integration_set(st: State<'_, AppState>, id: String, on: bool) -> Result<Vec<Integration>> {
    let db = st.db.clone();
    blocking(move || {
        let list = platform::set(&std::env::current_exe()?, &id, on)?;
        lock(&db)?.set_setting(&platform::setting_key(&id), if on { "1" } else { "0" })?;
        Ok(list)
    }).await
}

/// The app's own data folder (database, trash, downloads), for Settings' About section.
#[tauri::command]
pub fn app_data_dir(st: State<'_, AppState>) -> String { st.data_dir.to_string_lossy().into_owned() }

/// The look on screen (theme, scheme, accent, the game, a custom theme's CSS), kept in look.json for gachamod setup:
/// repair and uninstall wear it (src-setup/src/look.rs). lib/theme.ts sends it whenever the theme changes.
#[tauri::command]
pub async fn save_look(st: State<'_, AppState>, look: serde_json::Value) -> Result<()> {
    let file = st.data_dir.join("look.json");
    blocking(move || {
        if !look.is_object() { return Err(Error::Invalid("A look is an object".into())); }
        let text = serde_json::to_string(&look)?;
        if text.len() > 512 * 1024 { return Ok(()); }
        // whole or not at all, and not at all when it holds this look already
        gacha_core::xxmi::write_atomic(&file, text.as_bytes())
    }).await
}

/// gachamod setup next to the app (an installed copy has it; a dev build doesn't).
fn setup_exe() -> Option<std::path::PathBuf> {
    #[cfg(windows)]
    return crate::own_setup::find();
    #[cfg(not(windows))]
    None
}

#[tauri::command]
pub fn setup_available() -> bool { setup_exe().is_some() }

/// Open gachamod setup for repair or uninstall. It runs on its own; a repair closes gachamod when it starts.
#[tauri::command]
pub fn setup_open() -> Result<()> {
    gacha_core::sandbox::refuse(gacha_core::sandbox::NO_SETUP)?;
    let _exe = setup_exe().ok_or_else(|| Error::NotSetUp("gachamod setup isn't next to gachamod. Run the installer again to get it.".into()))?;
    #[cfg(windows)]
    crate::own_setup::open(&_exe)?;
    Ok(())
}

/// The game's own exe icon as a 256 px PNG in the app's data folder, or null.
#[tauri::command]
pub async fn game_icon(st: State<'_, AppState>, game: String) -> Result<Option<String>> {
    let db = st.db.clone();
    let data = st.data_dir.clone();
    blocking(move || Ok(games::icon(&*lock(&db)?, &data, &game)?.map(|p| p.to_string_lossy().into_owned()))).await
}
