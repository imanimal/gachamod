//! Extensions and themes: installing from repos and files, and what extension pages may call. Owner: EXTENSIONS
//! area (docs/extensions.md). Pages are served by `serve` on the gmext:// scheme (lib.rs registers it).
use crate::commands::common::open_with_shell;
use crate::state::{blocking, blocking_job, AppState};
use gacha_core::extensions::made::{self, Answer, Made, Source};
use gacha_core::extensions::manage::{self, ModOption, OptionChange};
use gacha_core::extensions::{self as ext, AppStatus, DirEntry, FetchRequest, FetchResponse, IndexEntry, InstallResult, Installed, Manifest, Packed, Repo, ThemeMeta};
use gacha_core::model::{ModChange, Profile};
use gacha_core::profiles::SwitchReport;
use gacha_core::queue::{QueueItem, QueueRequest};
use gacha_core::{Error, Result};
use std::collections::BTreeMap;
use std::path::PathBuf;
use tauri::{Manager, State};

#[track_caller]
fn lock(db: &gacha_core::db::Shared) -> Result<gacha_core::db::Guard<'_>> {
    db.lock().map_err(|_| Error::Invalid("The app's database stopped responding. Restart gachamod".into()))
}

#[tauri::command]
pub async fn extensions_list(st: State<'_, AppState>) -> Result<Vec<Installed>> {
    let (db, data) = (st.db.clone(), st.data_dir.clone());
    blocking(move || ext::list(&*lock(&db)?, &data)).await
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Cached { at: i64, text: String }

/// Every repo's list. Lists that read are kept, so a repo that can't be reached, or sends a list this version can't
/// read, shows its last good list with `error` set. Without `refresh`, a list fetched in the last 6 hours is used as it is.
#[tauri::command]
pub async fn extensions_repos(st: State<'_, AppState>, refresh: bool) -> Result<Vec<Repo>> {
    let sources = ext::sources(&*lock(&st.db)?);
    let mut out = Vec::new();
    for source in sources {
        let key = ext::cache_key(&source);
        // a kept list that no longer reads (an older one, or one this version can't take) counts as none
        let cached = |ttl: i64| -> Option<(ext::Index, i64)> {
            let c: Cached = lock(&st.db).ok()?.cache_get(&key, ttl).ok()?.and_then(|t| serde_json::from_str(&t).ok())?;
            ext::parse_index(&c.text).ok().map(|ix| (ix, c.at))
        };
        let last_good = |error: String| match cached(30 * 86400) {
            Some((ix, at)) => (Some(ix), at, Some(error)),
            None => (None, 0, Some(error)),
        };
        let (ix, at, error) = match cached(6 * 3600).filter(|_| !refresh) {
            Some((ix, at)) => (Some(ix), at, None),
            None => match ext::fetch_index(&st.http, &source).await {
                // only a list that reads is kept, so one that doesn't never hides the last good one
                Ok(text) => match ext::parse_index(&text) {
                    Ok(ix) => {
                        let at = gacha_core::db::now();
                        if let Ok(d) = lock(&st.db) { let _ = d.cache_put(&key, &serde_json::to_string(&Cached { at, text })?); }
                        (Some(ix), at, None)
                    }
                    Err(e) => last_good(e.to_string()),
                },
                Err(e) => last_good(e.to_string()),
            },
        };
        let ix = ix.unwrap_or_default();
        let name = if ix.name.trim().is_empty() { url::Url::parse(&source).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_default() } else { ix.name };
        out.push(Repo { source, name, submit: ix.submit, packages: ix.packages, error, fetched_at: at });
    }
    Ok(out)
}

/// Download a package a repo lists, check it and install it. `yes`: the permissions the player said yes to
/// (`extensions::keys`), here and below.
#[tauri::command]
pub async fn extensions_install(st: State<'_, AppState>, source: String, entry: IndexEntry, yes: Vec<String>) -> Result<InstallResult> {
    let zip = ext::download_package(&st.http, &entry, &st.data_dir.join("staging")).await?;
    let (db, data) = (st.db.clone(), st.data_dir.clone());
    blocking(move || {
        // the downloaded zip goes whatever happens, a stuck database included
        let r = lock(&db).and_then(|d| ext::install_zip(&d, &data, &zip, Some(&entry), Some(source), &yes));
        let _ = std::fs::remove_file(&zip);
        r
    }).await
}

/// What a .zip or a folder holds, for the window that asks before it's installed.
#[tauri::command]
pub async fn extensions_peek(st: State<'_, AppState>, path: String) -> Result<Manifest> {
    let data = st.data_dir.clone();
    blocking(move || ext::peek(&data, &PathBuf::from(path))).await
}

/// Install a package from a .zip or a copy of a folder.
#[tauri::command]
pub async fn extensions_install_file(st: State<'_, AppState>, path: String, yes: Vec<String>) -> Result<InstallResult> {
    let (db, data) = (st.db.clone(), st.data_dir.clone());
    blocking(move || {
        let p = PathBuf::from(&path);
        if p.is_dir() { ext::install_folder(&*lock(&db)?, &data, &p, &yes) } else { ext::install_zip(&*lock(&db)?, &data, &p, None, None, &yes) }
    }).await
}

/// Use a package folder where it is, for making one.
#[tauri::command]
pub async fn extensions_link_folder(st: State<'_, AppState>, path: String, yes: Vec<String>) -> Result<Installed> {
    let (db, data) = (st.db.clone(), st.data_dir.clone());
    blocking(move || ext::link_folder(&*lock(&db)?, &data, &PathBuf::from(path), &yes)).await
}

/// Returns the trash key that `extensions_restore` takes (null for an unlinked folder).
#[tauri::command]
pub async fn extensions_remove(st: State<'_, AppState>, id: String) -> Result<Option<String>> {
    let (db, data) = (st.db.clone(), st.data_dir.clone());
    blocking(move || ext::remove(&*lock(&db)?, &data, &id)).await
}

#[tauri::command]
pub async fn extensions_restore(st: State<'_, AppState>, key: String) -> Result<InstallResult> {
    let (db, data) = (st.db.clone(), st.data_dir.clone());
    blocking(move || ext::restore(&*lock(&db)?, &data, &key)).await
}

#[tauri::command]
pub async fn extensions_set_enabled(st: State<'_, AppState>, id: String, on: bool, yes: Vec<String>) -> Result<()> {
    let (db, data) = (st.db.clone(), st.data_dir.clone());
    blocking(move || ext::set_enabled(&*lock(&db)?, &data, &id, on, &yes)).await
}

/// Take one permission away from a package, or give it back.
#[tauri::command]
pub async fn extensions_allow(st: State<'_, AppState>, id: String, key: String, on: bool) -> Result<()> {
    let (db, data) = (st.db.clone(), st.data_dir.clone());
    blocking(move || ext::allow(&*lock(&db)?, &data, &id, &key, on)).await
}

/// A package's theme files as JSON.
#[tauri::command]
pub async fn extensions_themes(st: State<'_, AppState>, id: String) -> Result<Vec<serde_json::Value>> {
    let (db, data) = (st.db.clone(), st.data_dir.clone());
    blocking(move || ext::themes(&*lock(&db)?, &data, &id)).await
}

/// The other apps a package works with: installed or not, and running when it says how to tell.
#[tauri::command]
pub async fn extensions_needs(st: State<'_, AppState>, id: String) -> Result<Vec<AppStatus>> {
    let (db, data) = (st.db.clone(), st.data_dir.clone());
    let m = blocking(move || {
        let e = ext::get(&*lock(&db)?, &data, &id)?;
        e.manifest.ok_or_else(|| Error::Invalid(e.problem.unwrap_or_default()))
    }).await?;
    let m2 = m.clone();
    let mut apps = blocking(move || Ok(ext::find_apps(&m2))).await?;
    ext::check_running(&m, &mut apps).await;
    Ok(apps)
}

fn active(st: &AppState, id: &str) -> Result<Manifest> { Ok(ext::active(&*lock(&st.db)?, &st.data_dir, id)?.0) }

/// Whether the page in an extension's frame is one gachamod served for it (`extensions::new_page_key`).
#[tauri::command(async)]
pub fn extensions_page_ready(id: String, key: String) -> bool { ext::page_key_ok(&id, &key) }

// ── what a page may change (gacha_core::extensions::manage), each through the app's own code ──

#[tauri::command]
pub async fn extensions_set_mods(st: State<'_, AppState>, id: String, game: String, ids: Vec<String>, on: bool) -> Result<ModChange> {
    let (db, data) = (st.db.clone(), st.data_dir.clone());
    blocking_job("extensions_set_mods", move || {
        let mut c = manage::set_mods(&*lock(&db)?, &data, &id, &game, &ids, on, gacha_core::progress::busy())?;
        c.notes.extend(gacha_core::devtools::after_change(&db));
        Ok(c)
    }).await
}

#[tauri::command]
pub async fn extensions_options(st: State<'_, AppState>, id: String, game: String, mod_id: String) -> Result<Vec<ModOption>> {
    let (db, data) = (st.db.clone(), st.data_dir.clone());
    blocking(move || manage::options(&*lock(&db)?, &data, &id, &game, &mod_id)).await
}

#[tauri::command]
pub async fn extensions_set_options(st: State<'_, AppState>, id: String, game: String, mod_id: String, values: BTreeMap<String, String>) -> Result<Vec<OptionChange>> {
    let (db, data) = (st.db.clone(), st.data_dir.clone());
    blocking(move || manage::set_options(&*lock(&db)?, &data, &id, &game, &mod_id, &values, gacha_core::progress::busy())).await
}

#[tauri::command]
pub async fn extensions_profiles(st: State<'_, AppState>, id: String, game: String) -> Result<Vec<Profile>> {
    let (db, data) = (st.db.clone(), st.data_dir.clone());
    blocking(move || manage::profiles(&*lock(&db)?, &data, &id, &game)).await
}

#[tauri::command]
pub async fn extensions_use_profile(st: State<'_, AppState>, id: String, game: String, profile: i64) -> Result<SwitchReport> {
    let (db, data) = (st.db.clone(), st.data_dir.clone());
    blocking_job("extensions_use_profile", move || {
        let mut r = manage::use_profile(&*lock(&db)?, &data, &id, &game, profile, gacha_core::progress::busy())?;
        r.change.notes.extend(gacha_core::devtools::after_change(&db));
        Ok(r)
    }).await
}

#[tauri::command]
pub async fn extensions_save_profile(st: State<'_, AppState>, id: String, game: String, name: String) -> Result<SwitchReport> {
    let (db, data) = (st.db.clone(), st.data_dir.clone());
    blocking_job("extensions_save_profile", move || manage::save_profile(&*lock(&db)?, &data, &id, &game, &name, gacha_core::progress::busy())).await
}

/// Queue the download an extension asked for, once the player said yes to it in gachamod's own window.
#[tauri::command]
pub async fn extensions_queue(app: tauri::AppHandle, st: State<'_, AppState>, id: String, game: String, req: QueueRequest) -> Result<QueueItem> {
    let req = manage::download(&*lock(&st.db)?, &st.data_dir, &id, &game, req)?;
    super::online::queue_add(app, st, req).await
}

// ── extensions made in the app (gacha_core::extensions::made) ──

/// Check an answer without keeping it: `files` (paths and texts), or a zip at `path`.
#[tauri::command]
pub async fn extensions_look(st: State<'_, AppState>, files: Option<BTreeMap<String, String>>, path: Option<String>) -> Result<Manifest> {
    let data = st.data_dir.clone();
    blocking(move || with_answer(files, path, |a| made::look(&data, a))).await
}

#[tauri::command]
pub async fn extensions_make(st: State<'_, AppState>, files: Option<BTreeMap<String, String>>, path: Option<String>, same: Option<String>, wish: String) -> Result<Made> {
    let (db, data) = (st.db.clone(), st.data_dir.clone());
    blocking(move || with_answer(files, path, |a| made::make(&*lock(&db)?, &data, a, same.as_deref(), &wish))).await
}

fn with_answer<T>(files: Option<BTreeMap<String, String>>, path: Option<String>, f: impl FnOnce(&Answer) -> Result<T>) -> Result<T> {
    match (files, path) {
        (Some(files), _) => f(&Answer::Files(&files)),
        (None, Some(p)) => f(&Answer::Zip(&PathBuf::from(p))),
        (None, None) => Err(Error::Invalid("The answer has no files".into())),
    }
}

/// A made package's files and what was asked for so far, for the prompt that changes it.
#[tauri::command]
pub async fn extensions_made(st: State<'_, AppState>, id: String) -> Result<Source> {
    let (db, data) = (st.db.clone(), st.data_dir.clone());
    blocking(move || made::source(&*lock(&db)?, &data, &id)).await
}

#[tauri::command]
pub async fn extensions_open_app(st: State<'_, AppState>, id: String, name: String) -> Result<()> {
    let m = active(&st, &id)?;
    let data = st.data_dir.clone();
    let target = blocking(move || ext::open_target(&m, &data, &name)).await?;
    open_with_shell(&target)
}

#[tauri::command]
pub async fn extensions_fetch(st: State<'_, AppState>, id: String, req: FetchRequest) -> Result<FetchResponse> {
    let m = active(&st, &id)?;
    ext::fetch(&m, req).await
}

#[tauri::command]
pub async fn extensions_read_file(st: State<'_, AppState>, id: String, path: String) -> Result<String> {
    let m = active(&st, &id)?;
    let data = st.data_dir.clone();
    blocking(move || ext::read_file(&m, &data, &path)).await
}

#[tauri::command]
pub async fn extensions_list_dir(st: State<'_, AppState>, id: String, path: String) -> Result<Vec<DirEntry>> {
    let m = active(&st, &id)?;
    let data = st.data_dir.clone();
    blocking(move || ext::list_dir(&m, &data, &path)).await
}

#[tauri::command]
pub async fn extensions_storage_get(st: State<'_, AppState>, id: String) -> Result<serde_json::Map<String, serde_json::Value>> {
    active(&st, &id)?;
    let data = st.data_dir.clone();
    blocking(move || ext::storage_get(&data, &id)).await
}

#[tauri::command]
pub async fn extensions_storage_set(st: State<'_, AppState>, id: String, key: String, value: Option<serde_json::Value>) -> Result<()> {
    active(&st, &id)?;
    let data = st.data_dir.clone();
    blocking(move || ext::storage_set(&data, &id, &key, value.filter(|v| !v.is_null()))).await
}

/// Zip a package folder for sharing.
#[tauri::command]
pub async fn extensions_pack_folder(folder: String, out: String) -> Result<Packed> {
    blocking(move || ext::pack_folder(&PathBuf::from(folder), &PathBuf::from(out))).await
}

/// Package one custom theme for sharing.
#[tauri::command]
pub async fn extensions_pack_theme(theme: serde_json::Value, meta: ThemeMeta, out: String) -> Result<Packed> {
    blocking(move || ext::pack_theme(&theme, meta, &PathBuf::from(out))).await
}

// ── the gmext:// scheme: extension pages and their files ──

/// The page-side API, put first in every extension page (`window.gachamod`), with a key of its own in each
/// (`extensions::new_page_key`).
const BRIDGE: &str = include_str!("../../../src/lib/extension-bridge.js");
const KEY_SPOT: &str = "__GACHAMOD_PAGE_KEY__";

fn decode(path: &str) -> String {
    let b = path.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let hex = |c: u8| (c as char).to_digit(16);
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) { out.push((h * 16 + l) as u8); i += 3; continue; }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn mime(path: &std::path::Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
        Some("html" | "htm") => "text/html; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        Some("txt" | "md") => "text/plain; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("avif") => "image/avif",
        Some("woff2") => "font/woff2",
        Some("woff") => "font/woff",
        Some("ttf") => "font/ttf",
        Some("otf") => "font/otf",
        Some("mp3") => "audio/mpeg",
        Some("ogg") => "audio/ogg",
        Some("mp4") => "video/mp4",
        Some("webm") => "video/webm",
        _ => "application/octet-stream",
    }
}

/// What a page may load: its own files, pictures from GameBanana and the origins it asks for. Nothing it can
/// connect to by itself: web calls go through gachamod (`gachamod.fetch`), which checks them.
fn csp(m: &Manifest, nonce: &str) -> String {
    let me = "'self' http://gmext.localhost gmext:";
    let net = m.permissions.net.join(" ");
    format!("default-src 'none'; script-src {me} 'nonce-{nonce}'; style-src {me} 'unsafe-inline'; img-src {me} data: blob: https://images.gamebanana.com {net}; \
             font-src {me} data:; media-src {me} data: blob: {net}; connect-src 'none'; frame-src 'none'; worker-src 'none'; \
             object-src 'none'; form-action 'none'; base-uri 'none'")
}

/// The API script goes first in the page, before any of its own scripts. It's written into the page, so no other site can
/// load it and get a key; `nonce` lets it run where the page's own inline scripts don't.
fn inject(html: &[u8], key: &str, nonce: &str) -> Vec<u8> {
    let tag = format!("<script nonce=\"{nonce}\">{}</script>", BRIDGE.replace(KEY_SPOT, key));
    let text = String::from_utf8_lossy(html);
    let lower = text.to_ascii_lowercase();
    let at = ["<head", "<html"].iter().find_map(|t| lower.find(t).and_then(|i| lower[i..].find('>').map(|j| i + j + 1)));
    match at {
        Some(i) => format!("{}{tag}{}", &text[..i], &text[i..]).into_bytes(),
        None => format!("{tag}{text}").into_bytes(),
    }
}

pub fn serve(app: &tauri::AppHandle, req: &tauri::http::Request<Vec<u8>>) -> tauri::http::Response<Vec<u8>> {
    use tauri::http::{header, Response};
    let reply = |status: u16, kind: &str, body: Vec<u8>| Response::builder().status(status).header(header::CONTENT_TYPE, kind)
        .header("X-Content-Type-Options", "nosniff").header(header::CACHE_CONTROL, "no-store").body(body).unwrap_or_default();
    if req.method() != tauri::http::Method::GET { return reply(405, "text/plain", b"Only GET".to_vec()); }
    let path = decode(req.uri().path());
    let Some((id, rel)) = path.trim_start_matches('/').split_once('/') else { return reply(404, "text/plain", b"Not found".to_vec()) };
    let st = app.state::<AppState>();
    let found = match lock(&st.db) { Ok(db) => ext::page_file(&db, &st.data_dir, id, rel), Err(e) => Err(e) };
    let (m, file) = match found {
        Ok(Some(f)) => f,
        Ok(None) => return reply(404, "text/plain", b"Not found".to_vec()),
        Err(e) => return reply(403, "text/plain; charset=utf-8", e.to_string().into_bytes()),
    };
    let Ok(body) = std::fs::read(&file) else { return reply(404, "text/plain", b"Not found".to_vec()) };
    let kind = mime(&file);
    let nonce = ext::random_hex().unwrap_or_default();
    let body = match ext::new_page_key(id) {
        Ok(key) if kind.starts_with("text/html") => inject(&body, &key, &nonce),
        _ => body,
    };
    Response::builder().status(200).header(header::CONTENT_TYPE, kind).header("Content-Security-Policy", csp(&m, &nonce))
        .header("X-Content-Type-Options", "nosniff").header(header::CACHE_CONTROL, "no-store")
        .header("Referrer-Policy", "no-referrer").body(body).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    #[test]
    fn decodes_and_injects() {
        assert_eq!(super::decode("/a%20b/c%2Fd.html"), "/a b/c/d.html");
        assert_eq!(super::decode("/bad%2"), "/bad%2");
        let out = String::from_utf8(super::inject(b"<!doctype html><HTML><Head lang=x><title>t</title>", "k3y", "n0")).unwrap();
        assert!(out.starts_with("<!doctype html><HTML><Head lang=x><script nonce=\"n0\">"));
        assert!(out.ends_with("</script><title>t</title>"));
        assert!(out.contains("k3y") && !out.contains(super::KEY_SPOT), "the page got a key of its own");
        assert_eq!(out.matches("</script>").count(), 1, "nothing in the bridge ends its script early");
        assert!(String::from_utf8(super::inject(b"<p>x", "k", "n")).unwrap().starts_with("<script"));
    }

    #[test]
    fn a_page_runs_only_the_bridge_and_its_own_files() {
        let m = super::Manifest::default();
        let csp = super::csp(&m, "abc");
        assert!(csp.contains("script-src 'self' http://gmext.localhost gmext: 'nonce-abc';"), "{csp}");
        assert!(csp.contains("connect-src 'none'") && csp.contains("frame-src 'none'") && csp.contains("form-action 'none'"));
        assert!(!csp.contains("script-src 'unsafe-inline'"));
    }
}
