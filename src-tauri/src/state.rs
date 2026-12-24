//! Shared app state. Areas add what they need as their own types in gacha-core and a field here (docs/spec.md).
use gacha_core::db::{Db, Shared};
use gacha_core::queue::Queue;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::sync::Notify;

pub struct AppState {
    pub data_dir: PathBuf,
    pub db: Shared,
    pub http: reqwest::Client,
    /// The download queue (ONLINE area, runner.rs).
    pub queue: Arc<Mutex<Queue>>,
    /// Wakes the queue runner.
    pub pump: Arc<Notify>,
    /// Queue items whose running download the user cancelled.
    pub cancel: Arc<Mutex<std::collections::HashSet<u64>>>,
}

impl AppState {
    pub fn new(data_dir: PathBuf) -> gacha_core::Result<Self> {
        let db = Db::open(&data_dir.join("gachamod.sqlite"))?;
        // SYSTEM: the game table with the last remote game data read (curated/games.json), before anything lists games
        gacha_core::remote_games::load(&db);
        gacha_core::fixes::remote::load(&db);
        // SYSTEM: a game that is open already counts as running, also under a Different exe
        gacha_core::launch::note_other_exes(&db);
        let _ = db.cache_prune(gacha_core::db::now() - 7 * 86400);
        // SYSTEM: the window's cache clear asked for in Storage (before the window opens)
        gacha_core::storage::on_start(&data_dir);
        Ok(AppState {
            data_dir,
            db: db.shared(),
            http: gacha_core::http_client()?,
            queue: Default::default(),
            pump: Arc::new(Notify::new()),
            cancel: Default::default(),
        })
    }
}

/// Run blocking work (disk, database) off the async runtime's threads.
pub async fn blocking<T: Send + 'static>(f: impl FnOnce() -> gacha_core::Result<T> + Send + 'static) -> gacha_core::Result<T> {
    tauri::async_runtime::spawn_blocking(f).await.unwrap_or_else(|e| Err(gacha_core::Error::Invalid(e.to_string())))
}

/// `blocking` for a command whose work reports how far it is (gacha_core::progress): the UI fills the button that
/// called `key` (the command's name) as it goes.
pub async fn blocking_job<T: Send + 'static>(key: &'static str, f: impl FnOnce() -> gacha_core::Result<T> + Send + 'static) -> gacha_core::Result<T> {
    blocking(move || gacha_core::progress::scope(key, f)).await
}
