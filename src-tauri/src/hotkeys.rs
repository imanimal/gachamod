//! In-game hotkeys (gacha_core::hotkeys): registers the combos with Windows while a game runs and switches profile
//! when one is pressed. While no game runs the keys are only checked (registered and let go at once), so they never
//! block other apps outside play.
use crate::state::AppState;
use gacha_core::model::events;
use gacha_core::{hotkeys, launch, profiles};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Instant;
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

/// What a held combo does, worked out as it is registered: a press never waits for the database, which an install or a
/// profile switch can keep for seconds.
#[derive(Clone)]
enum Job { KeyList(String), Menu(String), Profile(String) }

/// Shortcut id -> what it does, for the keys held now. Presses read it on the window's thread, and registering a key waits
/// for that thread, so it is never kept locked while one is registered.
#[derive(Default)]
pub struct Held(Mutex<HashMap<u32, Job>>);

/// One `sync` at a time, so two don't interleave.
static SYNCING: Mutex<()> = Mutex::new(());

/// A combo Windows wouldn't give the app (another app holds it).
#[derive(Clone, serde::Serialize)]
pub struct Taken { pub combo: String, pub reason: String }

pub fn plugin<R: Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, sc, ev| { if ev.state() == ShortcutState::Pressed { pressed(app, sc); } })
        .build()
}

/// A field in the app listens for a new combo. Windows hands a combo gachamod holds only to gachamod's own handler, so
/// it would switch profiles instead of reaching the field: none is held meanwhile.
static PAUSED: AtomicBool = AtomicBool::new(false);

/// Register every combo again from the database. Returns the combos that couldn't be had.
pub fn sync<R: Runtime>(app: &AppHandle<R>) -> Vec<Taken> {
    let Some(st) = app.try_state::<AppState>() else { return vec![] };
    let _one = SYNCING.lock().unwrap_or_else(|e| e.into_inner());
    let running = launch::running_in(&launch::processes());
    let now = |games: Vec<(String, String)>| -> Vec<(String, String)> { games.into_iter().filter(|(g, _)| running.contains(&g.as_str())).collect() };
    // each combo with what it does, for the message when another app holds it
    let (combos, lists, menus): (Vec<(String, &str)>, _, _) = match st.db.lock() {
        Ok(d) => {
            let mut c: Vec<(String, &str)> = hotkeys::combos(&d).unwrap_or_default().into_iter().map(|k| (k, "switch profiles")).collect();
            // the key that opens the skin menu over each game (gacha_core::live, style "window")
            for (_, set) in gacha_core::live::menu_keys(&d) { if !c.iter().any(|(k, _)| *k == set.key) { c.push((set.key, "open the skin menu")); } }
            // and the key that shows the key list (gacha_core::keylist, style "window")
            for (_, key) in gacha_core::keylist::window_keys(&d) { if !c.iter().any(|(k, _)| *k == key) { c.push((key, "show the key list")); } }
            (c, now(gacha_core::keylist::window_keys(&d)), now(gacha_core::live::menu_keys(&d).into_iter().map(|(g, s)| (g, s.key)).collect()))
        }
        Err(_) => return vec![],
    };
    let game_of = |of: &[(String, String)], combo: &str| of.iter().find(|(_, k)| k == combo).map(|(g, _)| g.clone());
    let held = app.state::<Held>();
    let map = || held.0.lock().unwrap_or_else(|e| e.into_inner());
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    map().clear();
    if PAUSED.load(Ordering::SeqCst) { return vec![]; }
    let mut taken = Vec::new();
    for (combo, job) in combos {
        let sc = match hotkeys::plugin_form(&combo).parse::<Shortcut>() {
            Ok(s) => s,
            Err(e) => { taken.push(Taken { combo, reason: e.to_string() }); continue; }
        };
        let does = game_of(&lists, &combo).map(Job::KeyList).or_else(|| game_of(&menus, &combo).map(Job::Menu)).unwrap_or_else(|| Job::Profile(combo.clone()));
        map().insert(sc.id(), does);
        if gs.register(sc).is_err() {
            map().remove(&sc.id());
            // the words pick the button that opens the key's setting (src/lib/places.ts)
            taken.push(Taken { reason: format!("{combo} is used by another app, so it can't {job}. Pick another key"), combo });
        }
    }
    if running.is_empty() {
        let _ = gs.unregister_all();
        map().clear();
    }
    taken
}

/// A game started or stopped: hold the keys while one runs, and say when one is taken.
pub fn on_game_state<R: Runtime>(app: &AppHandle<R>, running: bool) {
    let taken = sync(app);
    if running {
        for t in taken { let _ = app.emit(events::TOAST, serde_json::json!({ "text": t.reason, "bad": true })); }
    }
}

/// When the key of the message being handled went down: on a busy PC that is long before now.
#[cfg(windows)]
fn went_down() -> Instant {
    use windows::Win32::{System::SystemInformation::GetTickCount, UI::WindowsAndMessaging::GetMessageTime};
    // SAFETY: both only read a number. They count from the PC's start and wrap at the same place
    let ago = unsafe { GetTickCount().wrapping_sub(GetMessageTime() as u32) };
    let now = Instant::now();
    // a message can carry a time a tick ahead
    if ago > u32::MAX / 2 { now } else { now.checked_sub(std::time::Duration::from_millis(ago.into())).unwrap_or(now) }
}
#[cfg(not(windows))]
fn went_down() -> Instant { Instant::now() }

/// Runs on the window's thread: nothing here may wait.
fn pressed<R: Runtime>(app: &AppHandle<R>, sc: &Shortcut) {
    let Some(job) = app.state::<Held>().0.lock().ok().and_then(|m| m.get(&sc.id()).cloned()) else { return };
    let app = app.clone();
    let combo = match job {
        Job::KeyList(game) => return crate::overlay::pressed(&app, &game, Some("keys"), went_down()),
        Job::Menu(game) => return crate::overlay::pressed(&app, &game, None, went_down()),
        Job::Profile(combo) => combo,
    };
    // switching renames folders: keep it off the thread that delivers key events
    tauri::async_runtime::spawn_blocking(move || {
        let toast = |text: String, bad: bool| { let _ = app.emit(events::TOAST, serde_json::json!({ "text": text, "bad": bad })); };
        let db = app.state::<AppState>().db.clone();
        for game in launch::running_in(&launch::processes()) {
            let Ok(d) = db.lock() else { return };
            if !hotkeys::enabled(&d) { return; }
            let id = match hotkeys::target(&d, &combo, game) { Ok(Some(id)) => id, _ => continue };
            if profiles::get(&d, id).is_ok_and(|p| p.active) { continue; }
            // the same switch the profile screen makes: live skins switch by keys; anything that needs a reload marks
            // the game changed, and the window asks for F10 (pressed only with "Reload when you go back" on)
            let r = profiles::activate(&d, id);
            drop(d);
            // live skins switch at once: the game is in front, so the taps reach it
            let missed = gacha_core::devtools::after_change(&db);
            match r {
                Ok(r) => {
                    let _ = app.emit(events::LIBRARY_CHANGED, serde_json::json!({ "game": game }));
                    let mut text = format!("Switched to {}", r.profile.name);
                    if r.vars_pending { text.push_str(". Mod options apply after you close the game"); }
                    toast(format!("{text}."), false);
                    if gacha_core::devtools::reload_owed(game) { for n in r.change.notes { toast(n, false); } }
                    for m in missed { toast(m, false); }
                }
                Err(e) => toast(e.to_string(), true),
            }
        }
    });
}

/// Register the hotkeys again after a profile's combo or a hotkey setting changed.
#[tauri::command]
pub async fn hotkeys_sync(app: AppHandle) -> gacha_core::Result<Vec<Taken>> {
    crate::state::blocking(move || Ok(sync(&app))).await
}

/// Let go of every hotkey while a field listens (`on`), or take them again. Answers like `hotkeys_sync`.
#[tauri::command]
pub async fn hotkeys_pause(app: AppHandle, on: bool) -> gacha_core::Result<Vec<Taken>> {
    PAUSED.store(on, Ordering::SeqCst);
    crate::state::blocking(move || Ok(sync(&app))).await
}
