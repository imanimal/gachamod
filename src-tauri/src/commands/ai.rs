//! The AI helper's native side: which chatbot desktop apps and chat CLIs are on this PC, the saved API keys, and
//! asking a chat CLI (gacha-core `chat_cli`) or a provider's API with the user's key (`gemini_api`, `claude_api`,
//! `openai_api`), the answer sent back piece by piece as "ai-chunk" events, each file it reads as an "ai-status" event
//! and its thinking as "ai-think" events. Owner: SETTINGS/AI area.
use crate::state::{blocking, blocking_job, AppState};
use gacha_core::ai_files::{self, JobFile, ModFiles};
use gacha_core::chat_cli::{self, Events, Options, Reply, Run};
use gacha_core::{api_keys, claude_api, gemini_api, openai_api, Error, Result};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, LazyLock, Mutex};
use tauri::{AppHandle, Emitter, State};

/// Ids of the chatbot apps found ("chatgpt", "claude", "copilot"). Store apps leave a folder under
/// %LOCALAPPDATA%\Packages named after their package; Claude's classic installer uses %LOCALAPPDATA%\AnthropicClaude.
/// Only folder names are checked; nothing is read from them.
#[tauri::command]
pub async fn ai_chatbots_installed() -> Vec<String> {
    tauri::async_runtime::spawn_blocking(find).await.unwrap_or_default()
}

fn find() -> Vec<String> {
    let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else { return Vec::new() };
    let packages: Vec<String> = std::fs::read_dir(local.join("Packages"))
        .map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().to_lowercase()).collect())
        .unwrap_or_default();
    let has = |prefix: &str| packages.iter().any(|p| p.starts_with(prefix));
    let mut out = Vec::new();
    if has("openai.chatgpt-desktop_") || local.join("Programs").join("ChatGPT").is_dir() {
        out.push("chatgpt".to_string());
    }
    if has("claude_") || has("anthropic.claude") || local.join("AnthropicClaude").is_dir() {
        out.push("claude".to_string());
    }
    if has("microsoft.copilot_") {
        out.push("copilot".to_string());
    }
    out
}

/// The chat CLIs on this PC: "claude", "codex", "agy", "gemini".
#[tauri::command]
pub async fn ai_clis() -> Vec<&'static str> {
    tauri::async_runtime::spawn_blocking(chat_cli::found).await.unwrap_or_default()
}

/// Requests running now, by the id the window gave them, so Stop can find them.
static RUNS: LazyLock<Mutex<HashMap<String, Arc<Run>>>> = LazyLock::new(Default::default);

#[derive(Clone, serde::Serialize)]
struct Chunk<'a> {
    id: &'a str,
    delta: &'a str,
    reset: bool,
}

#[derive(Clone, serde::Serialize)]
struct Status<'a> {
    id: &'a str,
    /// "read", "find", "search" or "work"
    kind: &'a str,
    on: &'a str,
    /// Calls made at once share a round.
    round: u32,
}

#[derive(Clone, serde::Serialize)]
struct Thought<'a> {
    id: &'a str,
    delta: &'a str,
}

/// Asks a chat CLI, or a provider's API with the saved key when `tool` is "gemini-api", "claude-api" or "openai-api",
/// with `files` as reference (a folder to read for Claude Code and Gemini CLI, pasted in for the rest) and the model
/// and thinking level in `opts`. The answer arrives as "ai-chunk" events while it is written, and whole in the reply
/// with what the run used.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn ai_run(app: AppHandle, st: State<'_, AppState>, id: String, tool: String, prompt: String, system: String, files: Option<Vec<JobFile>>, opts: Option<Options>) -> Result<Reply> {
    let files = files.unwrap_or_default();
    let opts = opts.unwrap_or_default();
    let run = Arc::new(Run::default());
    {
        let mut runs = RUNS.lock().unwrap();
        if runs.contains_key(&id) {
            return Err(Error::Invalid("That request is already running.".into()));
        }
        runs.insert(id.clone(), run.clone());
    }
    let dir = st.data_dir.join("ai");
    let key = id.clone();
    let reply = if matches!(tool.as_str(), "gemini-api" | "claude-api" | "openai-api") {
        let emit = |delta: &str, reset: bool| {
            let _ = app.emit("ai-chunk", Chunk { id: &id, delta, reset });
        };
        let think = |delta: &str| {
            let _ = app.emit("ai-think", Thought { id: &id, delta });
        };
        Ok(match tool.as_str() {
            "claude-api" => claude_api::ask(&dir, &prompt, &system, &files, &opts, &run, &emit, &think).await,
            "openai-api" => openai_api::ask(&dir, &prompt, &system, &files, &opts, &run, &emit, &think).await,
            _ => gemini_api::ask(&dir, &prompt, &system, &files, &opts, &run, &emit, &think).await,
        })
    } else {
        blocking(move || {
            let text = |delta: &str, reset: bool| {
                let _ = app.emit("ai-chunk", Chunk { id: &id, delta, reset });
            };
            let step = |kind: &str, on: &str, round: u32| {
                let _ = app.emit("ai-status", Status { id: &id, kind, on, round });
            };
            let think = |delta: &str| {
                let _ = app.emit("ai-think", Thought { id: &id, delta });
            };
            Ok(chat_cli::ask(&tool, &prompt, &system, &dir, &files, &opts, &run, &Events { text: &text, step: &step, think: &think }))
        })
        .await
    };
    RUNS.lock().unwrap().remove(&key);
    reply
}

/// The files of some mods (listing, inis with their section names, readmes), for the AI helper to send along with a
/// mod job, with up to `per_mod` bytes of text each.
#[tauri::command]
pub async fn ai_mod_files(st: State<'_, AppState>, game: String, ids: Vec<String>, per_mod: usize) -> Result<Vec<ModFiles>> {
    let db = st.db.clone();
    // one mod per lock, so toggles and scans can go in between the folder reads of a big batch
    blocking_job("ai_mod_files", move || Ok(gacha_core::progress::each(&ids).flat_map(|id| ai_files::mod_files(&db.lock().unwrap(), &game, std::slice::from_ref(id), per_mod)).collect())).await
}

/// The providers with a saved API key: "gemini", "claude", "openai". The keys themselves never go back to the window.
#[tauri::command]
pub fn ai_keys(st: State<'_, AppState>) -> Vec<&'static str> {
    api_keys::saved(&st.data_dir.join("ai"))
}

/// Checks a provider's API key with that provider and saves it.
#[tauri::command]
pub async fn ai_key_set(st: State<'_, AppState>, provider: String, key: String) -> Result<()> {
    let dir = st.data_dir.join("ai");
    match provider.as_str() {
        "gemini" => gemini_api::set_key(&dir, &key).await,
        "claude" => claude_api::set_key(&dir, &key).await,
        "openai" => openai_api::set_key(&dir, &key).await,
        _ => Err(Error::Invalid(format!("No such provider: {provider}"))),
    }
}

#[tauri::command]
pub async fn ai_key_remove(st: State<'_, AppState>, provider: String) -> Result<()> {
    let dir = st.data_dir.join("ai");
    let Some(provider) = api_keys::PROVIDERS.into_iter().find(|p| *p == provider) else {
        return Err(Error::Invalid(format!("No such provider: {provider}")));
    };
    blocking(move || api_keys::remove(&dir, provider)).await
}

/// Stops a request and the CLI it started.
#[tauri::command]
pub async fn ai_cancel(id: String) {
    let run = RUNS.lock().unwrap().get(&id).cloned();
    if let Some(run) = run {
        let _ = tauri::async_runtime::spawn_blocking(move || run.stop()).await;
    }
}

/// Opens a chat CLI in a console window so the user can sign in.
#[tauri::command]
pub async fn ai_cli_sign_in(st: State<'_, AppState>, tool: String) -> Result<()> {
    let dir = st.data_dir.join("ai");
    blocking(move || chat_cli::sign_in(&tool, &dir)).await
}
