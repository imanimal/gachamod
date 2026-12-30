//! gachamod core: everything that is not UI. The Tauri app in `src-tauri` is a thin layer of commands over it.
//! Areas and who owns them are listed in docs/spec.md.

pub mod aliases;
pub mod app_update;
pub mod archive;
pub mod ai_files;
pub mod api_keys;
pub mod backups;
pub mod blocked;
pub mod chat_cli;
pub mod claude_api;
pub mod db;
pub mod dpapi;
pub mod gemini_api;
pub mod devtools;
pub mod direct;
pub mod download;
pub mod extensions;
pub mod error;
pub mod fixers;
pub mod fixlog;
pub mod fixes;
pub mod fixtures;
pub mod games;
pub mod gb_account;
pub mod gb_browser;
pub mod hotkeys;
pub mod imm;
pub mod ini;
pub mod ingame_files;
pub mod install;
pub mod keys;
pub mod keylist;
pub mod launch;
pub mod leftovers;
pub mod libraries;
pub mod library;
/// Sub-mod suggestions. It sits with the library's files but is its own module, so library.rs stays one-on's.
#[path = "library/nesting.rs"]
pub mod nesting;
pub mod live;
pub mod gamecheck;
pub mod logs;
pub mod managers;
pub mod merged;
pub mod migrate;
pub mod mesh;
pub mod model;
pub mod nrmm;
pub mod onscreen_log;
pub mod openai_api;
pub mod originals;
pub mod otherkeys;
pub mod outfits;
pub mod owned;
pub mod pack;
pub mod paks;
pub mod patches;
pub mod placed;
pub mod platform;
pub mod playtime;
pub mod previews;
pub mod profiles;
pub mod progress;
pub mod queue;
pub mod reshade;
pub mod recycle;
pub mod registry;
pub mod remote_characters;
pub mod remote_games;
pub mod render_log;
pub mod reports;
pub mod reset;
pub mod sandbox;
pub mod settings_file;
pub mod shaders;
pub mod shortcuts;
pub mod steam;
pub mod storage;
pub mod telemetry;
pub mod translate;
pub mod votes;
pub mod watch;
pub mod wine;
pub mod xxmi;
pub mod xxmi_setup;

pub use error::{Error, Result};

pub const APP_NAME: &str = "gachamod";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Which build this is, counted up by scripts/release.mjs. Updates go by it and nobody sees it, so the version is whatever the owner
/// wants to call a release, the same number twice too.
pub const BUILD: u32 = {
    let (text, mut n, mut i) = (include_bytes!("../build.txt"), 0, 0);
    while i < text.len() { if text[i].is_ascii_digit() { n = n * 10 + (text[i] - b'0') as u32; } i += 1; }
    n
};
/// Another one after every update, also when the version stayed the same.
pub fn build_id() -> String { format!("{APP_VERSION}+{BUILD}") }
/// Sent as the User-Agent to GameBanana and anything else the app calls.
pub fn user_agent() -> String { format!("gachamod/{APP_VERSION}") }

/// The HTTP client every area shares (downloads, image fetches). A connection that goes quiet for 30 seconds fails
/// with an error instead of waiting forever; a download that does keeps its part and resumes on retry.
pub fn http_client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .user_agent(user_agent())
        .connect_timeout(std::time::Duration::from_secs(15))
        .read_timeout(std::time::Duration::from_secs(30))
        .build()?)
}
