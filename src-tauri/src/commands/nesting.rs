//! Sub-mod suggestion commands (gacha_core::nesting). Owner: LIBRARY area.
use crate::state::{blocking, AppState};
use gacha_core::nesting::{self, ParentSuggestion};
use gacha_core::Result;
use tauri::State;

fn lock(db: &gacha_core::db::Shared) -> Result<std::sync::MutexGuard<'_, gacha_core::db::Db>> {
    db.lock().map_err(|_| gacha_core::Error::Db("The local database is stuck after an earlier error. Restart gachamod".into()))
}

/// Mods that look like an add-on for another installed mod, without the pairs the player dismissed.
#[tauri::command]
pub async fn mods_suggest_parents(st: State<'_, AppState>, game: String) -> Result<Vec<ParentSuggestion>> {
    let db = st.db.clone();
    blocking(move || nesting::suggest_parents(&*lock(&db)?, &game)).await
}

/// Never suggest `parent_id` for `mod_id` again.
#[tauri::command]
pub async fn mods_dismiss_parent(st: State<'_, AppState>, game: String, mod_id: String, parent_id: String) -> Result<()> {
    let db = st.db.clone();
    blocking(move || nesting::dismiss_parent_suggestion(&*lock(&db)?, &game, &mod_id, &parent_id)).await
}
