//! Dragging mods out of the window as real files (ui/dnd.ts starts it when an in-app drag leaves the window). An
//! installed mod goes as its folder, a GameBanana mod as its downloaded archive; Windows' own drag (SHDoDragDrop with
//! the shell's data object for those paths) takes them, so Explorer, Discord or any app that takes files gets them,
//! with the usual Windows drag picture. Copy only: the drag never offers Move, so nothing leaves the Mods folder.
//! A mod folder goes as a copy made of hard links under `<data>/downloads/out/m-<id>/`, named without DISABLED and
//! without gachamod's sidecar and compiled shaders, when the Mods folder is on the same drive (`linked_copy`); else
//! the folder itself.
//! `drag_fetch` gets a GameBanana file first, into `<data>/downloads/out/<file id>/` under the file's own name (a
//! copy the queue kept is linked instead). Anything in `out` older than a day goes at the next drag out or fetch.
//! Before the drag starts the window hears "drag-out" with the paths, so a drop back on gachamod itself is known as
//! its own (DropZone) and not installed again. Linux has no drag out yet. Owner: dnd.
use crate::state::{blocking, AppState};
use gacha_core::{download, install, library, Error, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, State};

/// Heard before the drag starts: the paths handed to Windows.
pub const EVENT_OUT: &str = "drag-out";
/// How far a `drag_fetch` is: `{ fileId, received, total }`.
pub const EVENT_FETCH: &str = "drag-fetch";
/// Fetched copies older than this go when the next one is fetched. A drop may still be copying the file a while
/// after the drag ends (Explorer copies big files in the background).
const KEEP_OUT: Duration = Duration::from_secs(24 * 3600);

/// A GameBanana file to get for a drag (the mod's best file, lib/gamebanana.ts bestFile).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchReq {
    pub game: String,
    pub file_id: u64,
    pub url: String,
    pub file_name: String,
    pub md5: Option<String>,
    pub size: u64,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Fetching { file_id: u64, received: u64, total: Option<u64> }

/// Hand the mods' folders (`ids`) and downloaded files (`files`, only from gachamod's downloads folder) to Windows'
/// drag, from where the pointer is now. Waits for the drop and says whether anything took them (false: cancelled with
/// Esc, let go before it started, or dropped where nothing takes files).
#[tauri::command]
pub async fn drag_out(app: AppHandle, window: tauri::WebviewWindow, st: State<'_, AppState>, game: String, ids: Vec<String>, files: Vec<String>) -> Result<bool> {
    let db = st.db.clone();
    let downloads = st.data_dir.join("downloads");
    let paths = blocking(move || {
        let d = db.lock().unwrap_or_else(|e| e.into_inner());
        let mut folders = Vec::new();
        for id in &ids { folders.push((id.clone(), library::mod_path(&d, &game, id)?)); }
        drop(d);
        if let Some((_, gone)) = folders.iter().find(|(_, p)| !p.is_dir()) {
            return Err(Error::detailed(Error::Invalid("That mod's folder isn't there anymore. Rescan to refresh the list".into()), gone.display()));
        }
        let files = files_out(&downloads, &files, KEEP_OUT)?;
        let out = downloads.join("out");
        let mut paths: Vec<PathBuf> = folders.into_iter().map(|(id, p)| linked_copy(&out, &id, &p).unwrap_or(p)).collect();
        paths.extend(files);
        Ok(paths)
    }).await?;
    if paths.is_empty() { return Ok(false); }
    let _ = window.emit(EVENT_OUT, serde_json::json!({ "paths": paths }));
    os_drag(&app, &window, paths).await
}

/// Get a GameBanana file to drag out, or the copy got before. Returns its path.
#[tauri::command]
pub async fn drag_fetch(app: AppHandle, st: State<'_, AppState>, req: FetchReq) -> Result<String> {
    let out = st.data_dir.join("downloads").join("out");
    let name = download::safe_file_name(if req.file_name.trim().is_empty() { "mod.zip" } else { req.file_name.trim() });
    let dir = out.join(req.file_id.to_string());
    let done = dir.join(&name);
    let kept = st.data_dir.join("downloads").join(download::safe_file_name(&req.game)).join(download::safe_file_name(&format!("{}-{}", req.file_id, req.file_name)));
    let md5 = req.md5.as_deref().map(|m| m.trim().to_ascii_lowercase()).filter(|m| !m.is_empty());
    let size = req.size;
    let (o, dn, kp, m) = (out.clone(), done.clone(), kept.clone(), md5.clone());
    let ready = blocking(move || {
        clean_out(&o, std::slice::from_ref(&dn), KEEP_OUT);
        if fits(&dn, m.as_deref(), size) { return Ok(true); }
        if fits(&kp, m.as_deref(), size) {
            std::fs::create_dir_all(dn.parent().unwrap_or(&o))?;
            let _ = std::fs::remove_file(&dn);
            if std::fs::hard_link(&kp, &dn).is_err() { std::fs::copy(&kp, &dn)?; }
            return Ok(true);
        }
        Ok(false)
    }).await?;
    if ready { return Ok(done.to_string_lossy().into_owned()); }

    let url = if req.file_id > 0 { format!("https://gamebanana.com/dl/{}", req.file_id) } else { req.url.clone() };
    if !(url.starts_with("https://") || url.starts_with("http://")) { return Err(Error::Invalid("The mod's file has no download link".into())); }
    let switch = Some(&download::GAMEBANANA);
    let file_id = req.file_id;
    let mut last = Instant::now() - Duration::from_secs(1);
    let got = download::download_noting(&st.http, &url, &dir, &name, switch, md5.as_deref(), |received, total| {
        if last.elapsed() >= Duration::from_millis(125) || total == Some(received) {
            last = Instant::now();
            let _ = app.emit(EVENT_FETCH, Fetching { file_id, received, total: total.or((size > 0).then_some(size)) });
        }
        true
    }, |_| {}).await?;
    Ok(got.path.to_string_lossy().into_owned())
}

/// The files a drag hands out, with what older drags left cleaned away. A file got more than a day ago is as good as
/// a new one, so the cleaning leaves the ones about to go.
fn files_out(downloads: &Path, files: &[String], age: Duration) -> Result<Vec<PathBuf>> {
    let files = files.iter().map(|f| handed_file(downloads, Path::new(f))).collect::<Result<Vec<_>>>()?;
    clean_out(&downloads.join("out"), &files, age);
    Ok(files)
}

/// A downloaded file a drag may hand out: only one inside gachamod's downloads folder.
fn handed_file(downloads: &Path, p: &Path) -> Result<PathBuf> {
    if p.is_file() && install::strictly_inside(downloads, p) { Ok(p.to_path_buf()) } else { Err(Error::Invalid("Only gachamod's own downloads can be dragged out".into())) }
}

/// The mod as its author shared it, for a drag out: `<out>/m-<id>/<name>`, the mod folder made again of hard links (no
/// copying, no extra space), named without the DISABLED prefix a mod that's off has, and without gachamod's own
/// sidecar file (the player's notes and tags) and the shaders it compiled ahead. None when links can't be made there (the Mods folder on another
/// drive than gachamod's data): the folder itself goes then.
fn linked_copy(out: &Path, id: &str, folder: &Path) -> Option<PathBuf> {
    let name = library::display_folder(folder.file_name()?.to_str()?);
    let root = out.join(format!("m-{}", download::safe_file_name(id)));
    let _ = install::remove_scratch(out, &root);
    let dest = root.join(download::safe_file_name(if name.is_empty() { "mod" } else { name }));
    fn link_tree(from: &Path, to: &Path, top: bool) -> std::io::Result<()> {
        std::fs::create_dir_all(to)?;
        for e in std::fs::read_dir(from)? {
            let e = e?;
            let kind = e.file_type()?;
            if (top && e.file_name() == gacha_core::model::SIDECAR_FILE) || gacha_core::shaders::is_copy(&e.path()) { continue; }
            if kind.is_dir() { link_tree(&e.path(), &to.join(e.file_name()), false)?; }
            else if kind.is_file() { std::fs::hard_link(e.path(), to.join(e.file_name()))?; }
        }
        Ok(())
    }
    match link_tree(folder, &dest, true) {
        Ok(()) => Some(dest),
        Err(_) => { let _ = install::remove_scratch(out, &root); None }
    }
}

/// `p` is a whole copy of the file: the same MD5 when GameBanana lists one, else the same size (a file id is never
/// reused for other bytes).
fn fits(p: &Path, md5: Option<&str>, size: u64) -> bool {
    if !p.is_file() { return false; }
    match md5 {
        Some(m) => gacha_core::archive::md5_file(p).is_ok_and(|h| h.eq_ignore_ascii_case(m)),
        None => size == 0 || std::fs::metadata(p).is_ok_and(|x| x.len() == size),
    }
}

/// Remove fetched files and linked mods older than `age`, except the files in `keep` (about to be used).
fn clean_out(out: &Path, keep: &[PathBuf], age: Duration) {
    let Ok(list) = std::fs::read_dir(out) else { return };
    for e in list.flatten() {
        if keep.iter().any(|k| k.starts_with(e.path())) { continue; }
        let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|a| a > age);
        if old { let _ = install::remove_scratch(out, &e.path()); }
    }
}

#[cfg(windows)]
async fn os_drag(app: &AppHandle, window: &tauri::WebviewWindow, paths: Vec<PathBuf>) -> Result<bool> {
    let hwnd = window.hwnd().map_err(|e| Error::Invalid(e.to_string()))?.0 as isize;
    let (tx, rx) = tokio::sync::oneshot::channel();
    // Windows' drag runs its own loop on the window's thread until the drop
    app.run_on_main_thread(move || { let _ = tx.send(win::drag(hwnd, &paths)); }).map_err(|e| Error::Invalid(e.to_string()))?;
    rx.await.map_err(|e| Error::Invalid(e.to_string()))?.map_err(|e| Error::detailed(Error::Invalid("Couldn't start dragging the files out".into()), e))
}

/// Put files on the clipboard, as Ctrl+C in Explorer does.
#[cfg(windows)]
pub async fn copy_files(app: &AppHandle, paths: Vec<PathBuf>) -> Result<()> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    // the window's thread has the OLE the clipboard needs
    app.run_on_main_thread(move || { let _ = tx.send(win::copy(&paths)); }).map_err(|e| Error::Invalid(e.to_string()))?;
    rx.await.map_err(|e| Error::Invalid(e.to_string()))?.map_err(|e| Error::detailed(Error::Invalid("Couldn't copy the file. Try again".into()), e))
}

#[cfg(not(windows))]
pub async fn copy_files(_app: &AppHandle, _paths: Vec<PathBuf>) -> Result<()> {
    Err(Error::Invalid("Copying the file works on Windows only for now".into()))
}

#[cfg(not(windows))]
async fn os_drag(_app: &AppHandle, _window: &tauri::WebviewWindow, _paths: Vec<PathBuf>) -> Result<bool> {
    Err(Error::Invalid("Dragging mods out of the window works on Windows only for now".into()))
}

#[cfg(windows)]
mod win {
    use std::os::windows::ffi::OsStrExt;
    use std::path::{Path, PathBuf};
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{E_INVALIDARG, HWND};
    use windows::Win32::System::Com::IDataObject;
    use windows::Win32::System::Ole::{IDropSource, OleFlushClipboard, OleInitialize, OleSetClipboard, DROPEFFECT_COPY, DROPEFFECT_NONE};
    use windows::Win32::UI::Shell::Common::ITEMIDLIST;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
    use windows::Win32::UI::Shell::{BHID_DataObject, ILCreateFromPathW, ILFree, SHCreateShellItemArrayFromIDLists, SHDoDragDrop};
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SWAPBUTTON};

    /// `p` as the shell parses it: UTF-16 with a closing NUL, without the `\\?\` start it can't read.
    fn shell_path(p: &Path) -> Vec<u16> {
        let s = p.to_string_lossy();
        let s = s.strip_prefix(r"\\?\UNC\").map(|r| format!(r"\\{r}")).or_else(|| s.strip_prefix(r"\\?\").map(str::to_string)).unwrap_or_else(|| s.into_owned());
        std::ffi::OsStr::new(&s).encode_wide().chain(Some(0)).collect()
    }

    /// The shell's own data object for these files and folders: what Explorer hands out when you drag them from it
    /// (file list, shell items, names), so every app that takes a drop of files takes it.
    pub fn data_object(paths: &[PathBuf]) -> windows::core::Result<IDataObject> {
        unsafe {
            let mut pidls: Vec<*mut ITEMIDLIST> = Vec::with_capacity(paths.len());
            for p in paths {
                let wide = shell_path(p);
                let pidl = ILCreateFromPathW(PCWSTR(wide.as_ptr()));
                if pidl.is_null() {
                    for q in pidls { ILFree(Some(q)); }
                    return Err(E_INVALIDARG.into());
                }
                pidls.push(pidl);
            }
            let list: Vec<*const ITEMIDLIST> = pidls.iter().map(|p| *p as *const ITEMIDLIST).collect();
            let items = SHCreateShellItemArrayFromIDLists(&list);
            for q in pidls { ILFree(Some(q)); }
            items?.BindToHandler(None, &BHID_DataObject)
        }
    }

    /// The files on the clipboard. Flushed, so they stay there once gachamod is closed.
    pub fn copy(paths: &[PathBuf]) -> windows::core::Result<()> {
        unsafe {
            let _ = OleInitialize(None);
            OleSetClipboard(&data_object(paths)?)?;
            OleFlushClipboard()
        }
    }

    /// The main mouse button (the right one when the buttons are swapped) is held down right now.
    fn button_held() -> bool {
        let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
        let key = if swapped { VK_RBUTTON } else { VK_LBUTTON };
        unsafe { GetAsyncKeyState(key.0 as i32) as u16 & 0x8000 != 0 }
    }

    /// Windows' drag of `paths` from where the pointer is, copy only. True when something took the drop.
    pub fn drag(hwnd: isize, paths: &[PathBuf]) -> windows::core::Result<bool> { drag_while(button_held(), hwnd, paths) }
    /// `held`: a mouse button is down. Tests pass `false` and never ask for the real one: with a button down by chance,
    /// a real drag would hang on the pointer of whoever is at the PC.
    pub(super) fn drag_while(held: bool, hwnd: isize, paths: &[PathBuf]) -> windows::core::Result<bool> {
        // let go already (just past the window's edge, before this started): Windows' drag would drop the files
        // wherever the pointer is at once, so there is no drag
        if !held { return Ok(false); }
        // the window's thread has OLE already (the web view's drops); this only makes sure
        unsafe { let _ = OleInitialize(None); }
        let data = data_object(paths)?;
        let effect = unsafe { SHDoDragDrop(Some(HWND(hwnd as *mut _)), &data, None::<&IDropSource>, DROPEFFECT_COPY)? };
        Ok(effect != DROPEFFECT_NONE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn only_files_in_the_downloads_folder_can_be_handed_out() {
        let tmp = tempfile::tempdir().unwrap();
        let downloads = tmp.path().join("downloads");
        fs::create_dir_all(downloads.join("out").join("7")).unwrap();
        let ours = downloads.join("out").join("7").join("Mod.zip");
        fs::write(&ours, b"zip").unwrap();
        let other = tmp.path().join("Mod.zip");
        fs::write(&other, b"zip").unwrap();
        assert_eq!(handed_file(&downloads, &ours).unwrap(), ours);
        assert!(handed_file(&downloads, &other).is_err());
        assert!(handed_file(&downloads, &downloads.join("out").join("..").join("..").join("Mod.zip")).is_err());
        assert!(handed_file(&downloads, &downloads.join("out")).is_err(), "a folder is not a downloaded file");
    }

    #[test]
    fn a_mod_that_is_off_goes_out_under_its_own_name_without_the_sidecar() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join("Mods").join("DISABLED Beach Walk");
        fs::create_dir_all(folder.join("Textures")).unwrap();
        fs::write(folder.join("mod.ini"), b"[TextureOverrideBody]").unwrap();
        fs::write(folder.join("Textures").join("Body.dds"), b"dds").unwrap();
        fs::write(folder.join(gacha_core::model::SIDECAR_FILE), b"{\"notes\":\"mine\"}").unwrap();
        fs::write(folder.join("Textures").join("menu.hlsl"), b"hlsl").unwrap();
        fs::write(folder.join("Textures").join("menu.ps_5_0.8000.bin"), b"made here").unwrap();
        let out = tmp.path().join("downloads").join("out");
        fs::create_dir_all(&out).unwrap();
        let copy = linked_copy(&out, "abc", &folder).expect("links on the same drive");
        assert_eq!(copy, out.join("m-abc").join("Beach Walk"));
        assert_eq!(fs::read(copy.join("mod.ini")).unwrap(), b"[TextureOverrideBody]");
        assert_eq!(fs::read(copy.join("Textures").join("Body.dds")).unwrap(), b"dds");
        assert!(!copy.join(gacha_core::model::SIDECAR_FILE).exists(), "the player's notes stay home");
        assert!(copy.join("Textures").join("menu.hlsl").exists() && !copy.join("Textures").join("menu.ps_5_0.8000.bin").exists());
        // a second drag makes it again, and clearing it never touches the mod
        let again = linked_copy(&out, "abc", &folder).unwrap();
        assert_eq!(again, copy);
        clean_out(&out, &[], Duration::ZERO);
        assert!(!out.join("m-abc").exists());
        assert_eq!(fs::read(folder.join("Textures").join("Body.dds")).unwrap(), b"dds");
        assert!(folder.join(gacha_core::model::SIDECAR_FILE).exists());
    }

    #[test]
    fn a_copy_fits_by_hash_or_else_by_size() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("a.zip");
        fs::write(&p, b"hello").unwrap();
        assert!(fits(&p, Some("5D41402ABC4B2A76B9719D911017C592"), 0), "the hash of \"hello\", any case");
        assert!(!fits(&p, Some("00000000000000000000000000000000"), 5));
        assert!(fits(&p, None, 5));
        assert!(!fits(&p, None, 6));
        assert!(!fits(&tmp.path().join("missing.zip"), None, 0));
    }

    #[test]
    fn old_fetched_copies_go_but_not_the_one_in_use() {
        let tmp = tempfile::tempdir().unwrap();
        let out = tmp.path().join("out");
        for id in ["1", "2"] {
            fs::create_dir_all(out.join(id)).unwrap();
            fs::write(out.join(id).join("m.zip"), b"x").unwrap();
        }
        let fetching = [out.join("2").join("m.zip")];
        clean_out(&out, &fetching, Duration::from_secs(3600));
        assert!(out.join("1").exists() && out.join("2").exists(), "nothing is old yet");
        clean_out(&out, &fetching, Duration::ZERO);
        assert!(!out.join("1").exists(), "an old copy goes");
        assert!(out.join("2").exists(), "the one being fetched stays");
    }

    /// Its archive was got by an earlier drag, longer ago than old ones are kept: it goes out, the others are cleaned.
    #[test]
    fn an_old_archive_can_be_dragged_out_again() {
        let tmp = tempfile::tempdir().unwrap();
        let out = tmp.path().join("out");
        for id in ["1", "2"] {
            fs::create_dir_all(out.join(id)).unwrap();
            fs::write(out.join(id).join("m.zip"), b"x").unwrap();
        }
        let again = out.join("2").join("m.zip");
        let files = [again.to_string_lossy().into_owned()];
        assert_eq!(files_out(tmp.path(), &files, Duration::ZERO).unwrap(), std::slice::from_ref(&again));
        assert!(again.is_file() && !out.join("1").exists());
    }

    #[cfg(windows)]
    #[test]
    fn the_drag_hands_windows_exactly_these_paths() {
        use windows::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL};
        use windows::Win32::System::Ole::{OleInitialize, ReleaseStgMedium, CF_HDROP};
        use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join("Beach Walk");
        fs::create_dir_all(folder.join("textures")).unwrap();
        fs::write(folder.join("mod.ini"), b"[TextureOverride]").unwrap();
        let archive = tmp.path().join("Beach Walk v2.zip");
        fs::write(&archive, b"zip").unwrap();
        let want = vec![folder.clone(), archive.clone()];
        unsafe { let _ = OleInitialize(None); }
        let data = win::data_object(&want).expect("a data object for the folder and the file");
        let format = FORMATETC { cfFormat: CF_HDROP.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
        let mut medium = unsafe { data.GetData(&format) }.expect("the file list Explorer reads");
        let drop = HDROP(unsafe { medium.u.hGlobal.0 });
        let n = unsafe { DragQueryFileW(drop, u32::MAX, None) };
        let mut got = Vec::new();
        for i in 0..n {
            let len = unsafe { DragQueryFileW(drop, i, None) } as usize;
            let mut buf = vec![0u16; len + 1];
            unsafe { DragQueryFileW(drop, i, Some(&mut buf)) };
            got.push(PathBuf::from(String::from_utf16_lossy(&buf[..len])));
        }
        unsafe { ReleaseStgMedium(&mut medium) };
        let canon = |p: &Path| dunce_like(&fs::canonicalize(p).unwrap());
        assert_eq!(got.iter().map(|p| canon(p)).collect::<Vec<_>>(), want.iter().map(|p| canon(p)).collect::<Vec<_>>());
    }

    #[cfg(windows)]
    #[test]
    fn no_drag_starts_once_the_button_is_up() {
        // the files would otherwise drop wherever the pointer is
        let tmp = tempfile::tempdir().unwrap();
        assert!(!win::drag_while(false, 0, &[tmp.path().to_path_buf()]).unwrap());
    }

    #[cfg(windows)]
    #[test]
    fn a_missing_path_is_an_error_before_any_drag() {
        unsafe { let _ = windows::Win32::System::Ole::OleInitialize(None); }
        assert!(win::data_object(&[PathBuf::from(r"C:\__gachamod_no_such_folder__\x")]).is_err());
    }

    /// A canonical path without the `\\?\` start, to compare with what the shell lists.
    #[cfg(windows)]
    fn dunce_like(p: &Path) -> String { p.to_string_lossy().trim_start_matches(r"\\?\").to_lowercase() }
}
