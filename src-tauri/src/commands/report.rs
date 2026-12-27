//! Logs, crash reports, usage counts, feedback and the reports folder (gacha_core::logs, telemetry, reports), starting
//! as administrator, the desktop shortcuts (gacha_core::shortcuts), and the Testing page: sandbox copies
//! (gacha_core::sandbox) and its checklist. Owner: SYSTEM area (testing).
use crate::state::{blocking, blocking_job, AppState};
use gacha_core::Result;
use gacha_core::reports::{self, Context, Report};
use gacha_core::sandbox::{self, Made};
use gacha_core::telemetry::{self, Feedback, FeedbackSent, UiEvent};
use gacha_core::{devtools, gamecheck, logs, shortcuts};
use std::path::{Path, PathBuf};
use tauri::State;

#[track_caller]
fn lock(db: &gacha_core::db::Shared) -> Result<gacha_core::db::Guard<'_>> {
    db.lock().map_err(|_| gacha_core::Error::Db("The local database is stuck after an earlier error. Restart gachamod".into()))
}

#[tauri::command]
pub async fn report_state(st: State<'_, AppState>) -> Result<telemetry::State> {
    let db = st.db.clone();
    blocking(move || Ok(telemetry::state(&*lock(&db)?))).await
}

/// Turn usage counts or crash reports on or off.
#[tauri::command]
pub async fn report_set(st: State<'_, AppState>, usage: Option<bool>, crashes: Option<bool>) -> Result<telemetry::State> {
    let db = st.db.clone();
    blocking(move || telemetry::set(&*lock(&db)?, usage, crashes)).await
}

/// Forget the install id usage counts and crash reports carry; the next one gets a new random id.
#[tauri::command]
pub async fn report_reset_id(st: State<'_, AppState>) -> Result<telemetry::State> {
    let db = st.db.clone();
    blocking(move || telemetry::reset_id(&*lock(&db)?)).await
}

/// Usage events from the window, sent with the next batch.
#[tauri::command]
pub async fn telemetry_events(st: State<'_, AppState>, events: Vec<UiEvent>) -> Result<()> {
    let db = st.db.clone();
    blocking(move || { telemetry::note(&*lock(&db)?, events); Ok(()) }).await
}

/// Feedback: saved as a report in `<data>/reports`, then sent.
#[tauri::command]
pub async fn feedback_send(st: State<'_, AppState>, feedback: Feedback) -> Result<FeedbackSent> {
    telemetry::send_feedback(&st.http, &st.db, feedback).await
}

#[derive(serde::Deserialize)]
pub struct LogLine { level: String, text: String }

/// Lines for gachamod.log from the window (failed calls, warnings).
#[tauri::command]
pub async fn log_write(lines: Vec<LogLine>) -> Result<()> {
    blocking(move || { for l in lines.iter().take(200) { logs::write_from_window(logs::Level::parse(&l.level), &l.text); } Ok(()) }).await
}

/// The end of gachamod.log, at most `max` bytes (for the console).
#[tauri::command]
pub async fn log_tail(max: usize) -> Result<String> {
    blocking(move || Ok(logs::tail(max.min(2_000_000)))).await
}

/// An error in the window's code, kept as a crash report and, with what the window knows, as a report.
#[tauri::command]
pub async fn report_ui_error(st: State<'_, AppState>, message: String, stack: String, context: Option<Context>) -> Result<()> {
    let db = st.db.clone();
    blocking(move || {
        telemetry::ui_error(&message, &stack);
        let mut ctx = context.unwrap_or_default();
        ctx.errors.push(serde_json::json!({ "at": chrono::Utc::now().to_rfc3339(), "source": "window", "message": message, "stack": stack }));
        // the database may be held by whatever failed: the report goes without its parts then
        let d = db.try_lock().ok();
        let mut r = reports::build(d.as_deref(), "ui-error", None, ctx, serde_json::Value::Null);
        drop(d);
        reports::save(&mut r, None)?;
        Ok(())
    }).await
}

// ── reports (gacha_core::reports) ──

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportItem { path: PathBuf, id: String, kind: String, time: String, summary: String }

/// The newest `n` reports, newest first.
#[tauri::command]
pub async fn reports_list(n: usize) -> Result<Vec<ReportItem>> {
    blocking(move || Ok(reports::list(n.min(200)).into_iter()
        .map(|(path, r)| ReportItem { path, id: r.id, kind: r.kind, time: r.time, summary: r.summary }).collect())).await
}

/// The reports folder.
#[tauri::command]
pub fn reports_dir() -> Option<PathBuf> { reports::dir() }

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Saved { path: PathBuf, report: Report }

/// Save a report from the Testing page (kind "testing"): its checklist goes in `extra`.
#[tauri::command]
pub async fn report_save(st: State<'_, AppState>, words: Option<String>, context: Option<Context>, extra: serde_json::Value) -> Result<Saved> {
    let db = st.db.clone();
    blocking(move || {
        let mut r = reports::build(Some(&*lock(&db)?), "testing", words.as_deref(), context.unwrap_or_default(), extra);
        let path = reports::save(&mut r, None)?;
        Ok(Saved { path, report: r })
    }).await
}

// ── testing: sandbox copies (gacha_core::sandbox) and the Testing page's checklist ──

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SandboxInfo { root: PathBuf, data: PathBuf }

/// This copy's sandbox, or None for the real gachamod.
#[tauri::command]
pub fn sandbox_info(st: State<'_, AppState>) -> Option<SandboxInfo> {
    sandbox::root().map(|root| SandboxInfo { root, data: st.data_dir.clone() })
}

/// The managers the fixtures can fake, and their games.
#[tauri::command]
pub fn sandbox_managers() -> Vec<gacha_core::fixtures::FixtureManager> { gacha_core::fixtures::managers() }

/// Sandboxes made before, newest first.
#[tauri::command]
pub async fn sandbox_list() -> Result<Vec<Made>> { blocking(|| Ok(sandbox::list(&sandbox::base()))).await }

/// Where the checklist lives: the real copy's data folder, which the copies it starts are told about.
fn tests_home(data_dir: &Path) -> PathBuf {
    std::env::var_os(sandbox::TESTS_ENV).filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| data_dir.to_path_buf())
}

/// Start this gachamod.exe again in the sandbox `root`. A gachamod set to always start as administrator can only be
/// started through Windows' shell, which drops the environment, so the folder also goes on the command line.
fn start_copy(root: &Path, tests: &Path) -> Result<()> {
    let exe = std::env::current_exe()?;
    let mut cmd = std::process::Command::new(&exe);
    cmd.arg(format!("{}{}", sandbox::ARG, root.display())).env(sandbox::ENV, root).env(sandbox::TESTS_ENV, tests).env_remove("GACHAMOD_DATA")
        .current_dir(root).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    match cmd.spawn() {
        Ok(_) => { logs::info(format!("started a sandbox copy in {}", root.display())); Ok(()) }
        // ERROR_ELEVATION_REQUIRED
        Err(e) if e.raw_os_error() == Some(740) => gacha_core::launch::shell_start(&exe, &format!("{}\"{}\"", sandbox::ARG, root.display()), root),
        Err(e) => Err(e.into()),
    }
}

/// Make a sandbox and start a copy of gachamod in it. `kind`: "fresh" (`games`, every one when empty, on a PC that `has`
/// this much), "from" (`manager`'s fake library for `games[0]`), or "copy" (a copy of the real folder `from` as
/// `games[0]`'s Mods).
#[tauri::command]
pub async fn sandbox_start(st: State<'_, AppState>, kind: String, games: Vec<String>, has: Option<sandbox::Has>, manager: Option<String>, from: Option<String>) -> Result<Made> {
    let tests = tests_home(&st.data_dir);
    let has = has.unwrap_or_default();
    blocking_job("sandbox_start", move || {
        let tag = match kind.as_str() {
            "fresh" => sandbox::fresh_tag(&games, has),
            "from" => format!("{}-{}", manager.as_deref().unwrap_or("none"), games.first().map(String::as_str).unwrap_or("")),
            _ => format!("copy-{}", games.first().map(String::as_str).unwrap_or("")),
        };
        let root = sandbox::new_root(&sandbox::base(), &tag)?;
        let made = match kind.as_str() {
            "fresh" => sandbox::make_fresh(&root, &games, has),
            "from" => sandbox::make_from(&root, manager.as_deref().unwrap_or_default(), games.first().map(String::as_str)),
            "copy" => match (games.first(), from) {
                (Some(g), Some(f)) => sandbox::make_copy(&root, g, Path::new(&f)),
                _ => Err(gacha_core::Error::Invalid("Pick a game and a folder first".into())),
            },
            _ => Err(gacha_core::Error::Invalid(format!("Unknown sandbox kind {kind}"))),
        };
        // a half-made sandbox isn't left behind
        let made = made.inspect_err(|_| { let _ = std::fs::remove_dir_all(&root); })?;
        start_copy(&made.root, &tests)?;
        Ok(made)
    }).await
}

/// Start a copy of gachamod in a sandbox made before.
#[tauri::command]
pub async fn sandbox_open(st: State<'_, AppState>, root: String) -> Result<()> {
    let tests = tests_home(&st.data_dir);
    blocking(move || {
        let root = PathBuf::from(root);
        if !root.join("data").is_dir() || !root.starts_with(sandbox::base()) { return Err(gacha_core::Error::NotSetUp("That sandbox is gone".into())); }
        start_copy(&root, &tests)
    }).await
}

/// Quit this sandbox copy (the sandbox bar's Close sandbox). The real gachamod can't be closed this way.
#[tauri::command]
pub fn sandbox_close(app: tauri::AppHandle) -> Result<()> {
    if !sandbox::on() { return Err(gacha_core::Error::Invalid("This isn't a sandbox copy".into())); }
    logs::quitting();
    app.exit(0);
    Ok(())
}

fn tests_file(data_dir: &Path) -> PathBuf { tests_home(data_dir).join("testing").join("checks.json") }

/// The Testing page's checklist: each check's result and note.
#[tauri::command]
pub async fn tests_get(st: State<'_, AppState>) -> Result<serde_json::Value> {
    let file = tests_file(&st.data_dir);
    blocking(move || read_checks(&file)).await
}

/// The saved checklist, Null when there is none. One that can't be read goes to a name of its own first: the page
/// starts empty then, and its first mark saves over `checks.json`.
fn read_checks(file: &Path) -> Result<serde_json::Value> {
    let read = match std::fs::read(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(serde_json::Value::Null),
        r => r.map_err(gacha_core::Error::from).and_then(|b| Ok(serde_json::from_slice(&b)?)),
    };
    read.or_else(|e| {
        let name = (1..).map(|n| if n == 1 { "checks.json.bad".to_string() } else { format!("checks.json.bad{n}") })
            .find(|n| !file.with_file_name(n).exists()).unwrap_or_default();
        std::fs::rename(file, file.with_file_name(&name))?;
        Err(gacha_core::Error::detailed(gacha_core::Error::Invalid(format!("Your saved test results are damaged. They're kept as {name}, and the list starts empty")), e))
    })
}

#[tauri::command]
pub async fn tests_set(st: State<'_, AppState>, state: serde_json::Value) -> Result<()> {
    let file = tests_file(&st.data_dir);
    blocking(move || {
        if let Some(p) = file.parent() { std::fs::create_dir_all(p)?; }
        gacha_core::xxmi::write_atomic(&file, serde_json::to_string_pretty(&state).unwrap_or_default().as_bytes())
    }).await
}

// ── Check this game (gacha_core::gamecheck) ──

/// What gachamod reads about a game's setup by itself.
#[tauri::command]
pub async fn game_check_setup(st: State<'_, AppState>, game: String) -> Result<gamecheck::Setup> {
    let db = st.db.clone();
    blocking(move || gamecheck::setup(&*lock(&db)?, &game)).await
}

/// What the game last saved for a live group, and when.
#[tauri::command]
pub async fn game_check_saved(st: State<'_, AppState>, game: String, group: u32) -> Result<gamecheck::SavedPick> {
    let db = st.db.clone();
    blocking(move || gamecheck::saved_pick(&*lock(&db)?, &game, group)).await
}

/// How gachamod opened the skin menu for the game since `since` (ms since 1970), if it did.
#[tauri::command]
pub fn game_check_menu(game: String, since: u64) -> Option<String> { gamecheck::menu_opened(&game, since) }

#[tauri::command]
pub async fn game_check_send(st: State<'_, AppState>, report: gamecheck::Report) -> Result<()> {
    gamecheck::send(&st.http, &st.db, report).await
}

#[derive(serde::Serialize)]
pub struct AdminState { elevated: bool, always: bool }

fn admin_now() -> AdminState { AdminState { elevated: devtools::self_elevated(), always: devtools::always_admin() } }

#[tauri::command]
pub async fn admin_state() -> Result<AdminState> { blocking(|| Ok(admin_now())).await }

/// Start as administrator every time (from the next start), or stop.
#[tauri::command]
pub async fn admin_set_always(on: bool) -> Result<AdminState> {
    blocking(move || {
        devtools::set_always_admin(on)?;
        logs::info(if on { "gachamod starts as administrator from now on" } else { "gachamod no longer starts as administrator" });
        Ok(admin_now())
    }).await
}

/// Which desktop shortcuts are there: gachamod's, quickstart's and the games' own quickstarts.
#[tauri::command]
pub async fn shortcuts_state() -> Result<shortcuts::State> { blocking(|| Ok(shortcuts::state())).await }

/// Make a desktop shortcut (again).
#[tauri::command]
pub async fn shortcuts_create(st: State<'_, AppState>, kind: shortcuts::Kind) -> Result<shortcuts::State> {
    let (db, data) = (st.db.clone(), st.data_dir.clone());
    blocking(move || {
        sandbox::refuse(sandbox::NO_SHORTCUTS)?;
        let s = shortcuts::create(kind, &*lock(&db)?, &data)?;
        logs::info(format!("Made the {kind:?} shortcut on the desktop"));
        Ok(s)
    }).await
}

/// Take a desktop shortcut away.
#[tauri::command]
pub async fn shortcuts_remove(kind: shortcuts::Kind) -> Result<shortcuts::State> {
    blocking(move || { sandbox::refuse(sandbox::NO_SHORTCUTS)?; shortcuts::remove(kind) }).await
}

/// Make a game's own quickstart on the desktop (again), with the game's icon.
#[tauri::command]
pub async fn shortcuts_create_game(st: State<'_, AppState>, game: String) -> Result<shortcuts::State> {
    let (db, data) = (st.db.clone(), st.data_dir.clone());
    blocking(move || {
        sandbox::refuse(sandbox::NO_SHORTCUTS)?;
        let s = shortcuts::create_game(&game, &*lock(&db)?, &data)?;
        logs::info(format!("Made the {game} quickstart on the desktop"));
        Ok(s)
    }).await
}

#[tauri::command]
pub async fn shortcuts_remove_game(game: String) -> Result<shortcuts::State> {
    blocking(move || { sandbox::refuse(sandbox::NO_SHORTCUTS)?; shortcuts::remove_game(&game) }).await
}

/// The game the quickstart shortcut starts is now `game`: its icon follows. A sandbox copy leaves the real shortcut
/// alone.
#[tauri::command]
pub async fn shortcuts_follow(st: State<'_, AppState>, game: String) -> Result<()> {
    if sandbox::on() { return Ok(()); }
    let (db, data) = (st.db.clone(), st.data_dir.clone());
    blocking(move || shortcuts::follow(&game, &*lock(&db)?, &data)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    /// This test program started again as a sandbox copy, which is one from its first moment to its last.
    #[test]
    fn a_sandbox_copy_refuses_what_reaches_the_pc() {
        let tmp = tempfile::tempdir().unwrap();
        let out = std::process::Command::new(std::env::current_exe().unwrap()).args(["--ignored", "--exact", "commands::report::tests::in_a_sandbox_copy"])
            .env(sandbox::ENV, tmp.path()).output().unwrap();
        let said = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success() && said.contains("1 passed"), "{said}{}", String::from_utf8_lossy(&out.stderr));
    }

    #[test]
    #[ignore = "a_sandbox_copy_refuses_what_reaches_the_pc starts it"]
    fn in_a_sandbox_copy() {
        use tauri::async_runtime::block_on;
        // before anything that would touch the PC
        assert!(sandbox::on());
        let no = |r: Option<gacha_core::Error>| r.map(|e| e.to_string());
        assert_eq!(no(block_on(shortcuts_remove(shortcuts::Kind::App)).err()).as_deref(), Some(sandbox::NO_SHORTCUTS));
        assert_eq!(no(block_on(shortcuts_remove_game("zzz".into())).err()).as_deref(), Some(sandbox::NO_SHORTCUTS));
        assert_eq!(no(block_on(admin_set_always(true)).err()).as_deref(), Some(sandbox::NO_ADMIN));
        assert_eq!(no(crate::commands::system::setup_open().err()).as_deref(), Some(sandbox::NO_SETUP));
        assert!(no(block_on(crate::cli::cli_set_path(true)).err()).is_some_and(|e| e.contains("PATH")));
        assert!(no(block_on(crate::cli::cli_terminal()).err()).is_some_and(|e| e.contains("terminal")));
        #[cfg(windows)]
        assert!(crate::own_setup::find().is_none() && crate::own_setup::install("1.2.3", b"MZ", false).is_err());
        // these need the whole program around them, so the refusal is looked for in their first lines
        for (file, name) in [(include_str!("app.rs"), "app_update_install"), (include_str!("report.rs"), "shortcuts_create"), (include_str!("report.rs"), "shortcuts_create_game")] {
            let body = file.split_once(&format!("pub async fn {name}(")).unwrap().1;
            assert!(body.lines().take(4).any(|l| l.contains("sandbox::refuse(")), "{name}");
        }
    }

    /// A checklist that can't be read is set aside before the page starts an empty one, and never over an earlier one.
    #[test]
    fn a_damaged_checklist_is_kept() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("checks.json");
        assert!(read_checks(&file).unwrap().is_null());
        std::fs::write(&file, r#"{"v":1,"results":{"a":{"r":"pass"}}}"#).unwrap();
        assert_eq!(read_checks(&file).unwrap()["results"]["a"]["r"], "pass");
        for (text, kept) in [("{\"v\":1,", "checks.json.bad"), ("", "checks.json.bad2")] {
            std::fs::write(&file, text).unwrap();
            assert!(read_checks(&file).unwrap_err().to_string().contains(&format!("kept as {kept},")));
            assert_eq!(std::fs::read_to_string(tmp.path().join(kept)).unwrap(), text);
            assert!(read_checks(&file).unwrap().is_null());
        }
    }
}
