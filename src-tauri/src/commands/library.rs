//! Library and character commands. Owner: LIBRARY area.
use crate::state::{blocking, blocking_job, AppState};
use gacha_core::library::{self, CharacterRef, MetaPatch, TrashEntry};
use gacha_core::model::{Character, ModChange, ModEntry, ModStates};
use gacha_core::Result;
use tauri::State;

/// The database, or a plain error when an earlier failure left it locked.
#[track_caller]
fn lock(db: &gacha_core::db::Shared) -> Result<gacha_core::db::Guard<'_>> {
    db.lock().map_err(|_| gacha_core::Error::Db("The local database is stuck after an earlier error. Restart gachamod".into()))
}

#[tauri::command]
pub async fn library_scan(st: State<'_, AppState>, game: String) -> Result<Vec<ModEntry>> {
    let db = st.db.clone();
    blocking_job("library_scan", move || {
        gacha_core::live::on_by_default(&*lock(&db)?, &game);
        library::scan(&db, &game)
    }).await
}

#[tauri::command]
pub async fn library_list(st: State<'_, AppState>, game: String) -> Result<Vec<ModEntry>> {
    let db = st.db.clone();
    blocking(move || library::list(&*lock(&db)?, &game)).await
}

#[tauri::command]
pub async fn mod_get(st: State<'_, AppState>, game: String, id: String) -> Result<ModEntry> {
    let db = st.db.clone();
    blocking(move || library::get(&*lock(&db)?, &game, &id)).await
}

/// Of `others`, the mods that change the same parts as any of `ids` (asked before turning mods on).
#[tauri::command]
pub async fn mods_overlapping(st: State<'_, AppState>, game: String, ids: Vec<String>, others: Vec<String>) -> Result<Vec<String>> {
    let db = st.db.clone();
    blocking_job("mods_overlapping", move || { let r = lock(&db)?.reader()?; library::overlapping(&r, &game, &ids, &others) }).await
}

/// The mods of `ids` that can be on together, the first named winning over the ones after it ("Turn all on" in Downloads).
#[tauri::command]
pub async fn mods_together(st: State<'_, AppState>, game: String, ids: Vec<String>) -> Result<Vec<String>> {
    let db = st.db.clone();
    blocking_job("mods_together", move || { let r = lock(&db)?.reader()?; Ok(library::together(&r, &game, &ids)?.0) }).await
}

/// For each of `ids` that is off while another skin of its character is on: that one's id.
#[tauri::command]
pub async fn mods_off_for(st: State<'_, AppState>, game: String, ids: Vec<String>) -> Result<std::collections::HashMap<String, String>> {
    let db = st.db.clone();
    blocking(move || { let r = lock(&db)?.reader()?; library::off_for(&r, &game, &ids) }).await
}

#[tauri::command]
/// `turn_off_others`: what the user picked when the UI asked about the character's other mods (None follows the
/// "<game>.oneSkin" setting). `states`: for an Undo or a Redo, how some mods were (`ModChange::states`); they go back to
/// exactly that and no other mod changes, whatever the rest says.
pub async fn mods_set_enabled(app: tauri::AppHandle, st: State<'_, AppState>, game: String, ids: Vec<String>, on: bool, turn_off_others: Option<bool>, states: Option<ModStates>) -> Result<ModChange> {
    let db = st.db.clone();
    blocking_job("mods_set_enabled", move || {
        let mut c = match states {
            Some(s) => {
                let c = library::put_back(&db, &game, &s)?;
                // skins can be back in in-game switching, or out of it
                super::ingame::menu_key(&app);
                c
            }
            None => library::set_enabled_with(&*lock(&db)?, &game, &ids, on, turn_off_others)?,
        };
        // live skins switch in the running game once the database is free, when it's in front
        c.notes.extend(gacha_core::devtools::after_change(&db));
        Ok(c)
    }).await
}

/// The folders inside a mod that hold their own inis, each on or off (library::parts).
#[tauri::command]
pub async fn mod_parts(st: State<'_, AppState>, game: String, id: String) -> Result<Vec<library::ModPart>> {
    let db = st.db.clone();
    blocking(move || library::parts(&*lock(&db)?, &game, &id)).await
}

#[tauri::command]
pub async fn mod_set_part(st: State<'_, AppState>, game: String, id: String, folder: String, on: bool) -> Result<ModEntry> {
    let db = st.db.clone();
    blocking_job("mod_set_part", move || library::set_part(&*lock(&db)?, &game, &id, &folder, on)).await
}

/// Make several mods the parts of one mod (library::merge).
#[tauri::command]
pub async fn mods_merge(st: State<'_, AppState>, game: String, ids: Vec<String>) -> Result<ModChange> {
    let db = st.db.clone();
    blocking_job("mods_merge", move || library::merge(&*lock(&db)?, &game, &ids)).await
}

/// Mods another manager kept as one that are several mods here (library::splits).
#[tauri::command]
pub async fn mods_splits(st: State<'_, AppState>, game: String) -> Result<Vec<library::Split>> {
    let db = st.db.clone();
    blocking(move || { let r = lock(&db)?.reader()?; library::splits(&r, &game) }).await
}

/// Make each of these folders one mod. `undo` in what comes back goes to `mods_take_apart`.
#[tauri::command]
pub async fn mods_put_together(app: tauri::AppHandle, st: State<'_, AppState>, game: String, folders: Vec<String>) -> Result<library::SplitsDone> {
    let db = st.db.clone();
    blocking_job("mods_put_together", move || {
        let mut done = library::put_together(&db, &game, &folders)?;
        super::ingame::menu_key(&app);
        done.notes.extend(gacha_core::devtools::after_change(&db));
        Ok(done)
    }).await
}

#[tauri::command]
pub async fn mods_take_apart(app: tauri::AppHandle, st: State<'_, AppState>, game: String, undo: Vec<library::SplitBack>) -> Result<ModChange> {
    let db = st.db.clone();
    blocking_job("mods_take_apart", move || {
        let mut c = library::take_apart(&db, &game, &undo)?;
        super::ingame::menu_key(&app);
        c.notes.extend(gacha_core::devtools::after_change(&db));
        Ok(c)
    }).await
}

#[tauri::command]
pub async fn mods_leave_splits(st: State<'_, AppState>, game: String, folders: Vec<String>) -> Result<()> {
    let db = st.db.clone();
    blocking(move || library::leave_splits(&*lock(&db)?, &game, &folders)).await
}

#[tauri::command]
pub async fn mod_update_meta(st: State<'_, AppState>, game: String, id: String, patch: MetaPatch) -> Result<ModEntry> {
    let db = st.db.clone();
    blocking(move || library::update_meta(&*lock(&db)?, &game, &id, &patch)).await
}

#[tauri::command]
pub async fn mods_remove(st: State<'_, AppState>, game: String, ids: Vec<String>) -> Result<ModChange> {
    let db = st.db.clone();
    let data = st.data_dir.clone();
    let later = db.clone();
    let change = blocking_job("mods_remove", move || library::remove_shared(&db, &data, &game, &ids)).await?;
    // what waits for Undo goes once that time has passed, also when nothing lists the trash then
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(library::UNDO_SECS as u64 + 5)).await;
        let _ = blocking(move || library::purge_expired_shared(&later)).await;
    });
    Ok(change)
}

#[tauri::command]
pub async fn trash_list(st: State<'_, AppState>, game: String) -> Result<Vec<TrashEntry>> {
    let db = st.db.clone();
    blocking(move || library::trash_list(&*lock(&db)?, &game)).await
}

#[tauri::command]
pub async fn trash_restore(st: State<'_, AppState>, id: i64) -> Result<ModChange> {
    let db = st.db.clone();
    blocking_job("trash_restore", move || library::trash_restore(&*lock(&db)?, id)).await
}

#[tauri::command]
pub async fn trash_purge(st: State<'_, AppState>, id: Option<i64>) -> Result<u64> {
    let db = st.db.clone();
    blocking_job("trash_purge", move || if id.is_some() { library::trash_purge(&*lock(&db)?, id) } else { library::purge_expired_shared(&db) }).await
}

#[tauri::command]
pub async fn characters_list(st: State<'_, AppState>, game: String) -> Result<Vec<Character>> {
    let db = st.db.clone();
    blocking(move || library::characters(&*lock(&db)?, &game)).await
}

#[tauri::command]
pub async fn characters_sync(st: State<'_, AppState>, game: String, list: Vec<CharacterRef>) -> Result<()> {
    let db = st.db.clone();
    blocking(move || library::characters_sync(&*lock(&db)?, &game, &list)).await
}

#[tauri::command]
pub async fn mods_mark_updates(st: State<'_, AppState>, game: String, ids: Vec<String>) -> Result<()> {
    let db = st.db.clone();
    blocking(move || library::mark_updates(&*lock(&db)?, &game, &ids)).await
}

/// Set or take away the GameBanana pages of mods (library/pages.rs).
#[tauri::command]
pub async fn mods_set_pages(st: State<'_, AppState>, game: String, links: Vec<library::PageLink>, itself: bool) -> Result<Vec<ModEntry>> {
    let db = st.db.clone();
    blocking(move || library::set_pages(&*lock(&db)?, &game, &links, itself)).await
}

/// Copy an image file into the mod's folder as its preview.
#[tauri::command]
pub async fn mod_set_preview(st: State<'_, AppState>, game: String, id: String, path: String) -> Result<ModEntry> {
    let db = st.db.clone();
    blocking(move || library::set_preview_file(&*lock(&db)?, &game, &id, std::path::Path::new(&path))).await
}

/// Save image bytes (a paste or a drop from a browser) as the mod's preview. The bytes come as the raw request body
/// (not a JSON array of numbers), and `game`, `id` and `ext` (png, jpg, webp or gif) as percent-encoded headers.
#[tauri::command]
pub async fn mod_set_preview_data(st: State<'_, AppState>, request: tauri::ipc::Request<'_>) -> Result<ModEntry> {
    let tauri::ipc::InvokeBody::Raw(data) = request.body() else {
        return Err(gacha_core::Error::Invalid("The picture didn't arrive as image bytes".into()));
    };
    let header = |name: &str| -> Result<String> {
        request.headers().get(name).and_then(|v| v.to_str().ok()).map(unpercent)
            .ok_or_else(|| gacha_core::Error::Invalid(format!("The picture came without its {name}")))
    };
    let (game, id, ext, data) = (header("game")?, header("id")?, header("ext")?, data.clone());
    let db = st.db.clone();
    blocking(move || library::set_preview(&*lock(&db)?, &game, &id, &data, &ext)).await
}

/// Undo encodeURIComponent: %XX escapes back to bytes, read as UTF-8.
fn unpercent(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = if b[i] == b'%' && i + 2 < b.len() && b[i + 1].is_ascii_hexdigit() && b[i + 2].is_ascii_hexdigit() {
            std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok())
        } else { None };
        match hex {
            Some(v) => { out.push(v); i += 3; }
            None => { out.push(b[i]); i += 1; }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The user's own preview as raw bytes (empty when there's none). The UI keeps it for Undo before replacing or
/// resetting it.
#[tauri::command]
pub async fn mod_custom_preview(st: State<'_, AppState>, game: String, id: String) -> Result<tauri::ipc::Response> {
    let db = st.db.clone();
    let bytes = blocking(move || library::custom_preview_bytes(&*lock(&db)?, &game, &id)).await?;
    Ok(tauri::ipc::Response::new(bytes.unwrap_or_default()))
}

#[tauri::command]
pub async fn mod_clear_preview(st: State<'_, AppState>, game: String, id: String) -> Result<ModEntry> {
    let db = st.db.clone();
    blocking(move || library::clear_preview(&*lock(&db)?, &game, &id)).await
}

/// Download a picture (GameBanana's first image) and save it as the mod's preview.<ext>.
#[tauri::command]
pub async fn mod_fetch_preview(st: State<'_, AppState>, game: String, id: String, url: String) -> Result<ModEntry> {
    let (bytes, ext) = gacha_core::previews::download(&st.http, &url).await?;
    let db = st.db.clone();
    blocking(move || library::save_fetched_preview(&*lock(&db)?, &game, &id, &bytes, &ext)).await
}

/// Removed mods of a game (or of every game with null): in the trash, then details only. Newest first.
#[tauri::command]
pub async fn archive_list(st: State<'_, AppState>, game: Option<String>) -> Result<Vec<library::ArchiveEntry>> {
    let db = st.db.clone();
    blocking_job("archive_list", move || {
        let _ = gacha_core::progress::aside(0.0, 0.9, || library::purge_expired_shared(&db));
        library::archive_list(&*lock(&db)?, game.as_deref())
    }).await
}

/// Forget removed mods for good ("t<trash id>" / "a<archive id>" keys). With `recycle`, files of mods with no
/// GameBanana link go to the Recycle Bin instead of being deleted.
#[tauri::command]
pub async fn archive_forget(st: State<'_, AppState>, keys: Vec<String>, recycle: Option<bool>) -> Result<u64> {
    let db = st.db.clone();
    blocking_job("archive_forget", move || library::archive_forget(&*lock(&db)?, &keys, recycle.unwrap_or(false))).await
}

#[cfg(test)]
mod tests {
    use super::unpercent;

    #[test]
    fn header_values_decode() {
        assert_eq!(unpercent("zzz"), "zzz");
        assert_eq!(unpercent("Mods%2FLucia%20Velvet"), "Mods/Lucia Velvet");
        assert_eq!(unpercent("%E6%98%9F"), "\u{661f}");
        // a lone or broken escape stays as written
        assert_eq!(unpercent("50%"), "50%");
        assert_eq!(unpercent("%zz%2"), "%zz%2");
    }
}
