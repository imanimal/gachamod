//! Commands every area uses: app info, settings, opening paths. Owner: skeleton (change with care).
use crate::state::{blocking, blocking_job, AppState};
use gacha_core::Result;
use tauri::State;

#[tauri::command]
pub fn app_info() -> serde_json::Value {
    serde_json::json!({ "name": gacha_core::APP_NAME, "version": gacha_core::APP_VERSION })
}

/// A setting's value, or null.
#[tauri::command]
pub async fn settings_get(st: State<'_, AppState>, key: String) -> Result<Option<String>> {
    let db = st.db.clone();
    blocking(move || db.lock().unwrap().setting(&key)).await
}

#[tauri::command]
pub async fn settings_set(st: State<'_, AppState>, key: String, value: String) -> Result<()> {
    let db = st.db.clone();
    let purges = key == "trash.days";
    let save = move || {
        let d = db.lock().unwrap();
        d.set_setting(&key, &value)?;
        // a shorter trash time applies now
        if key == "trash.days" { drop(d); let _ = gacha_core::library::purge_expired_shared(&db); }
        // the rendering log stops or starts at once (WebView2's own log follows from the next start)
        if key == "render.log" { gacha_core::render_log::set_on(value != "0"); }
        // Linux: the command that starts Windows programs
        if key == gacha_core::wine::RUNNER_SETTING { gacha_core::wine::set_custom_runner(Some(value.clone())); }
        Ok(())
    };
    // only deleting the files of removed mods takes a while
    if purges { blocking_job("settings_set", save).await } else { blocking(save).await }
}

/// Open a file or folder with Windows (Explorer for folders).
#[tauri::command]
pub fn open_path(st: State<'_, AppState>, path: String) -> Result<()> {
    if !std::path::Path::new(&path).exists() { return Err(gacha_core::Error::Invalid("That file or folder isn't there anymore".into())); }
    // opening a downloaded fixer would run it without the question a fix asks first
    if gacha_core::fixers::is_fixer_file(&st.data_dir, std::path::Path::new(&path)) { return Err(gacha_core::Error::AskFirst); }
    open_with_shell(&path)
}

/// Show a file selected in Explorer.
#[tauri::command]
pub fn reveal_path(path: String) -> Result<()> {
    #[cfg(windows)]
    {
        // no file's name has a quote, and one would end the path here: what follows would be Explorer's to open
        if path.contains('"') { return Err(gacha_core::Error::Invalid("That file or folder isn't there anymore".into())); }
        use std::os::windows::process::CommandExt;
        std::process::Command::new("explorer").raw_arg(format!("/select,\"{path}\"")).spawn()?;
        Ok(())
    }
    // Linux file managers don't share a way to select a file, so the folder it's in opens
    #[cfg(not(windows))]
    {
        let p = std::path::Path::new(&path);
        match p.parent() {
            Some(dir) if !p.is_dir() => open_with_shell(&dir.to_string_lossy()),
            _ => open_with_shell(&path),
        }
    }
}

/// Open a web link in the default browser.
#[tauri::command]
pub fn open_url(url: String) -> Result<()> {
    // parsed, so the browser gets the normalized link (no spaces, control characters or a host it can't read)
    match url::Url::parse(&url) {
        Ok(u) if matches!(u.scheme(), "https" | "http") && u.host().is_some() => open_with_shell(u.as_str()),
        _ => Err(gacha_core::Error::Invalid("Only web links open in the browser".into())),
    }
}

pub fn open_with_shell(target: &str) -> Result<()> {
    gacha_core::launch::shell_open(target)
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn a_path_with_a_quote_never_reaches_explorer() {
        assert!(super::reveal_path("C:\\x\",\"C:\\Windows\\System32\\calc.exe".into()).is_err());
    }
}
