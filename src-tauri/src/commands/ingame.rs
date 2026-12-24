//! Switching skins in game without a reload (gacha-core live.rs, docs/ingame.md). Owner: INGAME area.
use crate::state::{blocking, blocking_job, AppState};
use gacha_core::keylist::{self, KeyList, KeyListSettings, ModKeyList};
use gacha_core::live::{self, LiveChange, LiveInfo, MenuSettings, Picked};
use gacha_core::Result;
use tauri::State;

#[track_caller]
fn lock(db: &gacha_core::db::Shared) -> Result<gacha_core::db::Guard<'_>> {
    db.lock().map_err(|_| gacha_core::Error::Db("The local database is stuck after an earlier error. Restart gachamod".into()))
}

#[tauri::command]
pub async fn live_info(st: State<'_, AppState>, game: String) -> Result<LiveInfo> {
    let db = st.db.clone();
    blocking(move || live::info(&*lock(&db)?, &game)).await
}

#[tauri::command]
pub async fn live_add(app: tauri::AppHandle, st: State<'_, AppState>, game: String, ids: Vec<String>) -> Result<LiveChange> {
    let db = st.db.clone();
    blocking_job("live_add", move || {
        let out = live::add(&*lock(&db)?, &game, &ids)?;
        menu_key(&app);
        Ok(out)
    }).await
}

#[tauri::command]
pub async fn live_remove(app: tauri::AppHandle, st: State<'_, AppState>, game: String, ids: Vec<String>) -> Result<LiveChange> {
    let db = st.db.clone();
    blocking_job("live_remove", move || {
        let out = live::remove(&*lock(&db)?, &game, &ids)?;
        menu_key(&app);
        Ok(out)
    }).await
}

/// Make every mod that has a character switch in game (and new ones as they arrive), or stop adding new ones.
#[tauri::command]
pub async fn live_set_all(app: tauri::AppHandle, st: State<'_, AppState>, game: String, on: bool) -> Result<LiveChange> {
    let db = st.db.clone();
    blocking_job("live_set_all", move || {
        let out = live::set_all(&*lock(&db)?, &game, on)?;
        menu_key(&app);
        Ok(out)
    }).await
}

/// The first live character gives a game its menu and the last one leaving takes it away: hold or let go of the
/// menu key, and make or drop the menu window, to match.
pub(super) fn menu_key(app: &tauri::AppHandle) {
    crate::hotkeys::sync(app);
    crate::overlay::on_game_state(app);
}

/// Change how the skin menu opens while playing, then hold or let go of its key.
#[tauri::command]
pub async fn live_menu_set(app: tauri::AppHandle, st: State<'_, AppState>, game: String, menu: MenuSettings) -> Result<MenuSettings> {
    let db = st.db.clone();
    blocking_job("live_menu_set", move || {
        let set = live::set_menu(&*lock(&db)?, &game, &menu)?;
        menu_key(&app);
        Ok(set)
    }).await
}

/// Start gachamod again as administrator, so its keys reach a game that runs as one. Windows asks first, in front of
/// the window that asked. False: the player said no, and gachamod carries on as it was.
#[tauri::command]
pub async fn app_restart_admin(app: tauri::AppHandle, window: tauri::WebviewWindow) -> Result<bool> {
    #[cfg(windows)]
    let owner = window.hwnd().map_or(0, |h| h.0 as isize);
    #[cfg(not(windows))]
    let owner = 0;
    let r = blocking(move || gacha_core::devtools::restart_elevated(owner)).await;
    if !matches!(r, Ok(true)) {
        // Windows' prompt took the keyboard and owned the window for a while: make sure the window takes clicks and
        // keys again
        if window.is_enabled().is_ok_and(|on| !on) {
            gacha_core::logs::warn("the window was left disabled after the administrator prompt");
            let _ = window.set_enabled(true);
        }
        let _ = window.set_focus();
        return r;
    }
    crate::commands::app::skip_update_on_quit(&app);
    app.exit(0);
    Ok(true)
}

/// Every mod of the game that has keys, with the key list's settings (gacha-core keylist.rs).
#[tauri::command]
pub async fn keylist_get(st: State<'_, AppState>, game: String) -> Result<KeyList> {
    let db = st.db.clone();
    // it reads the inis of every mod that is on: on a connection of its own, so nothing waits for it
    blocking_job("keylist_get", move || { let r = lock(&db)?.reader()?; keylist::list(&r, &game) }).await
}

/// Change the key list's settings, then hold or let go of its key.
#[tauri::command]
pub async fn keylist_set(app: tauri::AppHandle, st: State<'_, AppState>, game: String, settings: KeyListSettings) -> Result<KeyListSettings> {
    let db = st.db.clone();
    blocking_job("keylist_set", move || {
        let out = keylist::set(&*lock(&db)?, &game, &settings)?;
        menu_key(&app);
        Ok(out)
    }).await
}

/// Show one mod in the key list, leave it out, or go back to automatic (`listed` null).
#[tauri::command]
pub async fn keylist_choose(app: tauri::AppHandle, st: State<'_, AppState>, game: String, mod_id: String, listed: Option<bool>) -> Result<ModKeyList> {
    let db = st.db.clone();
    blocking_job("keylist_choose", move || {
        let out = keylist::choose(&*lock(&db)?, &game, &mod_id, listed)?;
        menu_key(&app);
        Ok(out)
    }).await
}

/// Several picks at once, each `[mod id, listed]` as in keylist_choose.
#[tauri::command]
pub async fn keylist_choose_many(app: tauri::AppHandle, st: State<'_, AppState>, game: String, picks: Vec<(String, Option<bool>)>) -> Result<()> {
    let db = st.db.clone();
    blocking_job("keylist_choose_many", move || {
        keylist::choose_many(&*lock(&db)?, &game, &picks)?;
        menu_key(&app);
        Ok(())
    }).await
}

/// Which look each toggle of these mods shows, as the game last saved it (mod id -> "ini|section" -> place).
#[tauri::command]
pub async fn keylist_values(st: State<'_, AppState>, game: String, ids: Vec<String>) -> Result<std::collections::HashMap<String, std::collections::HashMap<String, u32>>> {
    let db = st.db.clone();
    blocking(move || { let r = lock(&db)?.reader()?; keylist::values(&r, &game, &ids) }).await
}

/// Which look each toggle of these mods starts on in the mod itself, in the same form ("Reset toggles").
#[tauri::command]
pub async fn keylist_starts(st: State<'_, AppState>, game: String, ids: Vec<String>) -> Result<std::collections::HashMap<String, std::collections::HashMap<String, u32>>> {
    let db = st.db.clone();
    blocking(move || { let r = lock(&db)?.reader()?; keylist::starts(&r, &game, &ids) }).await
}

/// The names mods' GameBanana descriptions give their keys, found by the window (mod id -> "ini|section" -> name),
/// for the key list the game draws. True when anything changed.
#[tauri::command]
pub async fn keylist_names(st: State<'_, AppState>, game: String, names: std::collections::HashMap<String, std::collections::HashMap<String, String>>) -> Result<bool> {
    let db = st.db.clone();
    blocking(move || keylist::set_names(&*lock(&db)?, &game, &names)).await
}

/// Pick what a character shows (from gachamod's window). While the game runs the pick is sent to it when it's in front,
/// or once the player goes back to it (the database isn't held meanwhile).
#[tauri::command]
pub async fn live_pick(st: State<'_, AppState>, game: String, group: u32, slot: u32) -> Result<Picked> {
    let db = st.db.clone();
    blocking_job("live_pick", move || {
        let mut picked = live::pick(&*lock(&db)?, &game, group, slot)?;
        picked.note = gacha_core::devtools::after_change(&db).into_iter().next();
        // "Show in game": the skin has to be there when the player is back in it
        if picked.reload { gacha_core::devtools::reloads::ask(&game); }
        Ok(picked)
    }).await
}
