//! Mod internals, .gmod, IMM and No Reload Mod Manager commands. Owner: MODTOOLS area.
use crate::runner::{emit_snapshot, lk, persist};
use crate::state::{blocking, blocking_job, AppState};
use gacha_core::imm::{self, ImmInfo};
use gacha_core::merged::{self, SplitResult};
use gacha_core::nrmm::{self, NrmmInfo};
use gacha_core::mesh::{self, ModMesh};
use gacha_core::keys::{self, DrawRef, IniOutline, KeyClash, KeyEdit, KeyTarget, ModKeys, OnScreenAll, OnScreenMod};
use gacha_core::backups::Backup;
use gacha_core::fixers::{self, FixerFile, FixerRequest};
use gacha_core::fixes::{self, FixAll, FixInfo, ModHealth};
use gacha_core::ini::{self, ConflictGroup, HashHit, ModInspect, ModProblems, ProblemFix, VarValue};
use gacha_core::pack::{self, ExportPlan, ExportRequest, ExportResult, ImportOptions, ImportResult, PackPreview};
use gacha_core::Result;
use tauri::{Emitter, State};

#[tauri::command]
pub async fn mod_inspect(st: State<'_, AppState>, game: String, id: String) -> Result<ModInspect> {
    let db = st.db.clone();
    blocking(move || ini::inspect(&db.lock().unwrap(), &game, &id)).await
}

/// The mod's model for the 3D preview. The database is only held for the lookup, not while the files are read.
#[tauri::command]
pub async fn mod_mesh(st: State<'_, AppState>, game: String, id: String) -> Result<ModMesh> {
    let db = st.db.clone();
    blocking(move || {
        let (dir, saved) = mesh::source(&db.lock().unwrap(), &game, &id)?;
        mesh::read(&dir, &saved)
    }).await
}

#[tauri::command]
pub async fn mod_set_var(st: State<'_, AppState>, game: String, id: String, value: VarValue) -> Result<()> {
    let db = st.db.clone();
    blocking(move || ini::set_var(&db.lock().unwrap(), &game, &id, &value)).await
}

#[tauri::command]
pub async fn conflicts_scan(st: State<'_, AppState>, game: String) -> Result<Vec<ConflictGroup>> {
    let db = st.db.clone();
    blocking_job("conflicts_scan", move || { let r = db.lock().unwrap().reader()?; ini::conflicts(&r, &game) }).await
}

/// Ignore a conflict between these mods, or stop ignoring it. Nothing in the mods changes.
#[tauri::command]
pub async fn conflict_ignore(st: State<'_, AppState>, game: String, ids: Vec<String>, on: bool) -> Result<()> {
    let db = st.db.clone();
    blocking(move || ini::ignore_conflict(&db.lock().unwrap(), &game, &ids, on)).await
}

/// Ignore several conflicts at once (or stop): each group's mods are paired with each other only, then one recount.
#[tauri::command]
pub async fn conflict_ignore_groups(st: State<'_, AppState>, game: String, groups: Vec<Vec<String>>, on: bool) -> Result<()> {
    let db = st.db.clone();
    blocking(move || ini::ignore_conflicts(&db.lock().unwrap(), &game, &groups, on)).await
}

/// Take shared parts out of one mod (its override sections for `hashes` are commented out); the backup undoes it.
#[tauri::command]
pub async fn conflict_drop(st: State<'_, AppState>, game: String, id: String, hashes: Vec<String>) -> Result<Backup> {
    let db = st.db.clone();
    blocking(move || ini::drop_overrides(&db.lock().unwrap(), &game, &id, &hashes)).await
}

#[tauri::command]
pub async fn lint_scan(st: State<'_, AppState>, game: String) -> Result<Vec<ModProblems>> {
    let db = st.db.clone();
    blocking_job("lint_scan", move || { let r = db.lock().unwrap().reader()?; ini::lint(&r, &game) }).await
}

/// Make a fix `lint_scan` offered; the backup undoes it.
#[tauri::command]
pub async fn lint_fix(st: State<'_, AppState>, game: String, id: String, fix: ProblemFix) -> Result<Backup> {
    let db = st.db.clone();
    blocking(move || ini::apply_fix(&db.lock().unwrap(), &game, &id, &fix)).await
}

/// Split a mod made by GIMI's merge script into separate mods; the backup undoes it (rescan after).
#[tauri::command]
pub async fn merged_split(st: State<'_, AppState>, game: String, id: String) -> Result<SplitResult> {
    let db = st.db.clone();
    blocking_job("merged_split", move || merged::split(&db, &game, &id)).await
}

/// The fix data and fixers known for a game (Mods > Problems > Fixes).
#[tauri::command]
pub async fn fixes_info(game: String) -> Result<FixInfo> {
    blocking(move || Ok(fixes::info(&game))).await
}

/// Mods a game update broke (or that gachamod fixed).
#[tauri::command]
pub async fn fixes_health(st: State<'_, AppState>, game: String) -> Result<Vec<ModHealth>> {
    let db = st.db.clone();
    blocking_job("fixes_health", move || fixes::health(&db, &game)).await
}

/// Swap outdated hashes in these mods; each changed mod's backup undoes it.
#[tauri::command]
pub async fn fixes_apply(st: State<'_, AppState>, game: String, ids: Vec<String>) -> Result<FixAll> {
    let db = st.db.clone();
    blocking_job("fixes_apply", move || fixes::fix(&db, &game, &ids)).await
}

/// Fixers downloaded for a game (Mods > Problems > Fixes).
#[tauri::command]
pub async fn fixers_list(st: State<'_, AppState>, game: String) -> Result<Vec<FixerFile>> {
    let data = st.data_dir.clone();
    blocking(move || fixers::list(&data, &game)).await
}

/// Delete a downloaded fixer and its folder. It is downloaded again the next time a mod needs it.
#[tauri::command]
pub async fn fixers_remove(st: State<'_, AppState>, game: String, file_id: u64) -> Result<()> {
    let data = st.data_dir.clone();
    blocking(move || fixers::remove(&data, &game, file_id)).await
}

/// Download one file of a GameBanana fixer into the app's fixers folder. Nothing in it is run.
#[tauri::command]
pub async fn fixers_download(st: State<'_, AppState>, game: String, req: FixerRequest) -> Result<FixerFile> {
    fixers::fetch(&st.http, &st.data_dir, &game, req).await
}

/// Download a fixer that lives on GitHub (`source` is the link the fix data gives), or use the copy already here.
#[tauri::command]
pub async fn fixers_github(st: State<'_, AppState>, game: String, source: String, tool: String) -> Result<FixerFile> {
    fixers::fetch_github(&st.http, &st.data_dir, &game, &source, &tool).await
}

/// Run a downloaded fixer on one mod, with a backup that undoes it.
#[tauri::command]
pub async fn fixers_run(st: State<'_, AppState>, game: String, file_id: u64, mod_id: String) -> Result<fixers::FixerRun> {
    let (db, data) = (st.db.clone(), st.data_dir.clone());
    blocking(move || fixers::run_on_mod(&db, &data, &game, file_id, &mod_id)).await
}

/// Stop watching a fixer's window and go by what it changed so far.
#[tauri::command]
pub fn fixers_stop_waiting() { fixers::stop_waiting(); }

/// Run a fixer that has its own window once for several mods. Mods excluded from automatic fixes are left out, except
/// `by_hand`, the one mod the player started the fix on.
#[tauri::command]
pub async fn fixers_run_all(st: State<'_, AppState>, game: String, file_id: u64, mod_ids: Vec<String>, by_hand: Option<String>) -> Result<Vec<fixers::FixerRun>> {
    let (db, data) = (st.db.clone(), st.data_dir.clone());
    blocking(move || fixers::run_on_mods(&db, &data, &game, file_id, &mod_ids, by_hand.as_deref())).await
}

#[tauri::command]
pub async fn hash_lookup(st: State<'_, AppState>, game: String, hash: String) -> Result<Vec<HashHit>> {
    let db = st.db.clone();
    blocking_job("hash_lookup", move || { let r = db.lock().unwrap().reader()?; ini::hash_lookup(&r, &game, &hash) }).await
}

/// What an export would hold (counts, sizes, the links as text), for the export window.
#[tauri::command]
pub async fn pack_plan(st: State<'_, AppState>, req: ExportRequest) -> Result<ExportPlan> {
    let db = st.db.clone();
    blocking(move || pack::plan(&db.lock().unwrap(), &req)).await
}

/// Progress goes out as the event "pack-progress" `{ done, total }` (bytes).
#[tauri::command]
pub async fn pack_export(app: tauri::AppHandle, st: State<'_, AppState>, req: ExportRequest) -> Result<ExportResult> {
    let db = st.db.clone();
    blocking(move || pack::export(&db, &req, &|done, total| { let _ = app.emit("pack-progress", serde_json::json!({ "done": done, "total": total })); })).await
}

#[tauri::command]
pub async fn pack_inspect(st: State<'_, AppState>, path: String) -> Result<PackPreview> {
    let db = st.db.clone();
    blocking(move || pack::inspect(&db.lock().unwrap(), std::path::Path::new(&path))).await
}

/// Mods in the file as links go to the download queue, each carrying how to set it up.
#[tauri::command]
pub async fn pack_import(app: tauri::AppHandle, st: State<'_, AppState>, path: String, opts: ImportOptions) -> Result<ImportResult> {
    let db = st.db.clone();
    let a = app.clone();
    let mut r = blocking(move || {
        let mut r = pack::import(&db, std::path::Path::new(&path), &opts, &|done, total| { let _ = a.emit("pack-progress", serde_json::json!({ "done": done, "total": total })); })?;
        // a profile it switched to may have picked live skins
        r.notes.extend(gacha_core::devtools::after_change(&db));
        Ok(r)
    }).await?;
    let mut reqs = std::mem::take(&mut r.downloads);
    if !reqs.is_empty() {
        r.notes.extend(pack::resolve(&st.http, &mut reqs).await);
        let items: Vec<_> = { let mut q = lk(&st.queue); reqs.into_iter().map(|req| q.add(req)).collect() };
        for i in &items { persist(&st.db, i); }
        r.queued = items.len() as u32;
        st.pump.notify_one();
        emit_snapshot(&app);
    }
    Ok(r)
}

#[tauri::command]
pub async fn imm_detect(st: State<'_, AppState>) -> Result<ImmInfo> {
    let db = st.db.clone();
    blocking(move || imm::detect(&db.lock().unwrap())).await
}

#[tauri::command]
pub async fn imm_takeover(st: State<'_, AppState>, game: String) -> Result<ImportResult> {
    let db = st.db.clone();
    blocking_job("imm_takeover", move || imm::takeover(&db, &game)).await
}

#[tauri::command]
pub async fn nrmm_detect(st: State<'_, AppState>) -> Result<NrmmInfo> {
    let db = st.db.clone();
    blocking(move || nrmm::detect(&db.lock().unwrap())).await
}

#[tauri::command]
pub async fn nrmm_takeover(st: State<'_, AppState>, game: String) -> Result<ImportResult> {
    let db = st.db.clone();
    blocking_job("nrmm_takeover", move || nrmm::takeover(&db, &game)).await
}

// ── keys: rebinding, turning keys off, "only while on screen" and clashes ──

#[tauri::command]
pub async fn keys_list(st: State<'_, AppState>, game: String, id: String) -> Result<ModKeys> {
    let db = st.db.clone();
    blocking(move || keys::list(&db.lock().unwrap(), &game, &id)).await
}

#[tauri::command]
pub async fn keys_rebind(st: State<'_, AppState>, game: String, id: String, target: KeyTarget, binding: String) -> Result<KeyEdit> {
    let db = st.db.clone();
    blocking(move || keys::rebind(&db.lock().unwrap(), &game, &id, &target, &binding)).await
}

#[tauri::command]
pub async fn keys_set_off(st: State<'_, AppState>, game: String, id: String, ini: String, section: String, off: bool) -> Result<KeyEdit> {
    let db = st.db.clone();
    blocking(move || keys::set_off(&db.lock().unwrap(), &game, &id, &ini, &section, off)).await
}

#[tauri::command]
pub async fn keys_put_back(st: State<'_, AppState>, game: String, id: String) -> Result<KeyEdit> {
    let db = st.db.clone();
    blocking(move || keys::put_back(&db.lock().unwrap(), &game, &id)).await
}

#[tauri::command]
pub async fn keys_on_screen_mods(st: State<'_, AppState>, game: String) -> Result<Vec<OnScreenMod>> {
    let db = st.db.clone();
    blocking(move || keys::on_screen_mods(&db.lock().unwrap(), &game)).await
}

#[tauri::command]
pub async fn keys_on_screen(st: State<'_, AppState>, game: String, id: String, on: bool, draw: Option<Vec<DrawRef>>) -> Result<KeyEdit> {
    let db = st.db.clone();
    blocking(move || keys::on_screen(&db.lock().unwrap(), &game, &id, on, draw.as_deref())).await
}

#[tauri::command]
pub async fn keys_on_screen_all(st: State<'_, AppState>, game: String, on: bool) -> Result<OnScreenAll> {
    let db = st.db.clone();
    blocking_job("keys_on_screen_all", move || keys::on_screen_all(&db, &game, on)).await
}

#[tauri::command]
pub async fn keys_clashes(st: State<'_, AppState>, game: String) -> Result<Vec<KeyClash>> {
    let db = st.db.clone();
    blocking_job("keys_clashes", move || keys::clashes(&db.lock().unwrap(), &game)).await
}

#[tauri::command]
pub async fn keys_outline(st: State<'_, AppState>, game: String, id: String) -> Result<Vec<IniOutline>> {
    let db = st.db.clone();
    blocking(move || keys::outline(&db.lock().unwrap(), &game, &id)).await
}
