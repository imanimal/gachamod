//! Windows: where gachamod is installed, its registry values, processes, opening things and the Recycle Bin.
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};
use winreg::RegKey;

/// The uninstall entry the NSIS installer writes (Windows Settings, Installed apps).
pub const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\gachamod";
/// Choices the installer and the app share: `admin`, `adminAsked`, `desktopShortcut`, `quickstartShortcut`
/// (src-tauri/windows/hooks.nsh).
pub const PREFS_KEY: &str = r"Software\gachamod";
/// Where NSIS keeps the install folder.
pub const DIR_KEY: &str = r"Software\imanimal\gachamod";
pub const APP_EXE: &str = "gachamod.exe";
/// The app's identifier: its data lives in %APPDATA%\<this> and its web view's in %LOCALAPPDATA%\<this>.
pub const IDENTIFIER: &str = "app.gachamod.desktop";
const NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Debug)]
pub struct Installed {
    pub dir: PathBuf,
    pub version: Option<String>,
}

fn hkcu() -> RegKey { RegKey::predef(HKEY_CURRENT_USER) }

/// The installed copy from the registry. Its files may be gone (that's what repair is for).
pub fn installed() -> Option<Installed> {
    let un = hkcu().open_subkey_with_flags(UNINSTALL_KEY, KEY_READ).ok();
    let from_entry = un.as_ref().and_then(|k| k.get_value::<String, _>("InstallLocation").ok()).map(|s| s.trim_matches('"').to_string());
    let dir = still_there(from_entry.filter(|s| !s.is_empty()).map(PathBuf::from), last_dir())?;
    let version = un.and_then(|k| k.get_value::<String, _>("DisplayVersion").ok()).filter(|v| !v.is_empty());
    Some(Installed { dir, version })
}

/// `entry`: the folder in the uninstall entry. `last`: the one NSIS remembers, also once gachamod is uninstalled, so it only
/// counts while gachamod is in it.
fn still_there(entry: Option<PathBuf>, last: Option<PathBuf>) -> Option<PathBuf> { entry.or_else(|| last.filter(|d| d.join(APP_EXE).is_file())) }

/// The folder gachamod was last installed in.
fn last_dir() -> Option<PathBuf> { hkcu().open_subkey_with_flags(DIR_KEY, KEY_READ).ok()?.get_value::<String, _>("").ok().filter(|s| !s.is_empty()).map(PathBuf::from) }

/// Windows is set to light for apps.
pub fn windows_is_light() -> bool {
    hkcu().open_subkey_with_flags(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", KEY_READ).ok()
        .and_then(|k| k.get_value::<u32, _>("AppsUseLightTheme").ok()) == Some(1)
}

pub fn local_appdata() -> PathBuf { std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir) }
pub fn roaming_appdata() -> PathBuf { std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir) }
/// Where NSIS installs for one Windows account.
pub fn default_dir() -> PathBuf { local_appdata().join("gachamod") }
/// Where a fresh install goes when nobody picks a folder: where gachamod was before, by the rules for a picked folder
/// (`files::install_dir`), else NSIS's own.
pub fn usual_dir() -> PathBuf {
    last_dir().filter(|d| d.is_absolute() && d.ancestors().last().is_some_and(|drive| drive.is_dir())).map_or_else(default_dir, |d| crate::files::install_dir(&d))
}
/// gachamod's own data (database, downloads, trash, backups, logs) and its web view's (saved looks, cache).
pub fn data_dirs() -> [PathBuf; 2] { [roaming_appdata().join(IDENTIFIER), local_appdata().join(IDENTIFIER)] }

pub fn pref(name: &str) -> Option<String> { hkcu().open_subkey_with_flags(PREFS_KEY, KEY_READ).ok()?.get_value(name).ok() }
pub fn set_pref(name: &str, value: &str) -> std::io::Result<()> {
    let (k, _) = hkcu().create_subkey(PREFS_KEY)?;
    k.set_value(name, &value.to_string())
}

/// Windows' "Run this program as an administrator" for gachamod.exe, off: only when it's the flag the installer set.
pub fn clear_admin_flag(exe: &Path) {
    const LAYERS: &str = r"Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers";
    let Ok(k) = hkcu().open_subkey_with_flags(LAYERS, winreg::enums::KEY_READ | winreg::enums::KEY_SET_VALUE) else { return };
    let name = exe.to_string_lossy().into_owned();
    if k.get_value::<String, _>(&name).is_ok_and(|v| v.trim() == "~ RUNASADMIN") { let _ = k.delete_value(&name); }
}

/// Remove what gachamod keeps in the registry besides its uninstall entry (the "delete gachamod's data" choice).
pub fn forget_prefs() {
    let _ = hkcu().delete_subkey_all(PREFS_KEY);
    let _ = hkcu().delete_subkey_all(DIR_KEY);
    let _ = hkcu().delete_subkey(r"Software\imanimal"); // only when empty
}

/// Undo what NSIS writes, for an install whose uninstaller is missing: the uninstall entry, the shortcuts, and the
/// link and file handlers when they open this copy.
pub fn forget_install(dir: &Path) {
    let _ = hkcu().delete_subkey_all(UNINSTALL_KEY);
    let exe = dir.join(APP_EXE);
    let opens_here = |key: &str| hkcu().open_subkey_with_flags(format!(r"Software\Classes\{key}\shell\open\command"), KEY_READ).ok()
        .and_then(|k| k.get_value::<String, _>("").ok())
        .is_some_and(|v| v.to_ascii_lowercase().contains(&exe.to_string_lossy().to_ascii_lowercase()));
    for key in ["gachamod", "gachamod.pack", "quickstart.gachamod"] { if opens_here(key) { let _ = hkcu().delete_subkey_all(format!(r"Software\Classes\{key}")); } }
    let desk = desktop();
    for lnk in [roaming_appdata().join(r"Microsoft\Windows\Start Menu\Programs\gachamod.lnk"), desk.join("gachamod.lnk"), desk.join("gachamod quickstart.lnk")] {
        let _ = std::fs::remove_file(lnk);
    }
    // quickstarts for one game ("Zenless Zone Zero quickstart.lnk", gacha-core shortcuts.rs): their arguments,
    // gachamod://play/<game>, are in the shortcut file as UTF-16
    let play: Vec<u8> = "gachamod://play/".encode_utf16().flat_map(u16::to_le_bytes).collect();
    for e in std::fs::read_dir(&desk).into_iter().flatten().flatten() {
        if !e.file_name().to_string_lossy().ends_with(" quickstart.lnk") { continue; }
        if std::fs::read(e.path()).is_ok_and(|b| b.windows(play.len()).any(|w| w == play.as_slice())) { let _ = std::fs::remove_file(e.path()); }
    }
}

fn desktop() -> PathBuf { std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("Desktop")).unwrap_or_default() }

/// True when the gachamod.exe in `dir` is running. Another copy (a portable one, a build) doesn't count; a gachamod.exe
/// whose path Windows won't say does.
pub fn running_in(dir: &Path) -> bool {
    let want = dir.join(APP_EXE).display().to_string();
    let name = APP_EXE;
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE { return false; }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut found = false;
        if Process32FirstW(snap, &mut e) != 0 {
            loop {
                let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
                if String::from_utf16_lossy(&e.szExeFile[..len]).eq_ignore_ascii_case(name)
                    && image_path(e.th32ProcessID).map_or(true, |p| p.eq_ignore_ascii_case(&want)) { found = true; break; }
                if Process32NextW(snap, &mut e) == 0 { break; }
            }
        }
        CloseHandle(snap);
        found
    }
}

/// Close the gachamod.exe in `dir`, the way NSIS does: ask it to close, then end it. For what runs without the rights to
/// (`jobs::run_uninstaller`).
pub fn close_app(dir: &Path) {
    use windows_sys::Win32::System::RestartManager::{RmEndSession, RmForceShutdown, RmGetList, RmRegisterResources, RmShutdown, RmStartSession, CCH_RM_SESSION_KEY};
    let file = wide(dir.join(APP_EXE).as_os_str());
    let mut key = [0u16; CCH_RM_SESSION_KEY as usize + 1];
    let (mut session, mut needed, mut got, mut why) = (0u32, 0u32, 0u32, 0u32);
    // SAFETY: the session is ended once; the string is NUL-ended and outlives the calls; the out pointers are live locals.
    unsafe {
        if RmStartSession(&mut session, 0, key.as_mut_ptr()) != 0 { return; }
        if RmRegisterResources(session, 1, &file.as_ptr(), 0, std::ptr::null(), 0, std::ptr::null()) == 0 {
            RmGetList(session, &mut needed, &mut got, std::ptr::null_mut(), &mut why);
            if needed > 0 { RmShutdown(session, RmForceShutdown as u32, None); }
        }
        RmEndSession(session);
    }
}

fn image_path(pid: u32) -> Option<String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION};
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() { return None; }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(h);
        (ok != 0).then(|| String::from_utf16_lossy(&buf[..len as usize]))
    }
}

/// Start gachamod the way Explorer would: as the signed-in user even if setup was started as administrator, and
/// through Windows' administrator prompt when gachamod is set to run as administrator.
pub fn launch(exe: &Path) -> Result<(), String> {
    if !exe.exists() { return Err(format!("{} isn't there", exe.display())); }
    // by its full path: started by its name, an explorer.exe beside this setup would come first
    Command::new(gacha_trust::windows_dir().join("explorer.exe")).arg(exe).spawn().map(|_| ()).map_err(|e| format!("Couldn't start gachamod: {e}"))
}

/// gachamod starts with no window, only its tray icon (src-tauri background.rs BACKGROUND_ARG).
pub const BACKGROUND_ARG: &str = "--background";

/// Start gachamod in the background (`--background`) after an update it installed from there. Explorer, which
/// `launch` goes through, can't pass arguments, so this keeps the rights gachamod should have another way:
/// - setup isn't running as administrator (nor was the gachamod that started it): gachamod starts directly;
/// - it is, and the player chose administrator (`admin`, which `jobs::finish` follows too): gachamod starts directly
///   as administrator, without Windows asking again;
/// - it is, but the player didn't choose that (gachamod was restarted as administrator for a game): gachamod starts
///   as the signed-in user with the desktop's rights, the way gachamod's NSIS installer starts it after an update.
///
/// When none of that works (gachamod needs Windows' administrator prompt, no desktop to borrow rights from), it opens
/// the usual way instead, window and all, so it never stays closed after an update without a word.
pub fn launch_background(exe: &Path) -> Result<(), String> {
    if !exe.exists() { return Err(format!("{} isn't there", exe.display())); }
    let as_admin = pref("admin").as_deref() == Some("1");
    let started = if !gacha_trust::elevated() || as_admin {
        let dir = exe.parent().unwrap_or(exe);
        // its folder as the working folder, so setup's folder in %TEMP% can be deleted while gachamod runs
        Command::new(exe).arg(BACKGROUND_ARG).current_dir(dir).spawn().map(|_| ()).map_err(|e| e.to_string())
    } else {
        gacha_trust::start_as_user(exe, BACKGROUND_ARG).map(|_| ())
    };
    started.or_else(|_| launch(exe))
}

/// Run this setup again as administrator with `args`, without a window, and wait. False when Windows was told no.
pub fn run_as_admin(args: &str) -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::WaitForSingleObject;
    use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    let Ok(exe) = std::env::current_exe() else { return false };
    let (verb, file, args) = (wide(OsStr::new("runas")), wide(exe.as_os_str()), wide(OsStr::new(args)));
    // SAFETY: all zero is a valid SHELLEXECUTEINFOW; the strings are NUL-ended and outlive the call; the process handle is closed once.
    unsafe {
        let mut i: SHELLEXECUTEINFOW = std::mem::zeroed();
        i.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        i.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
        (i.lpVerb, i.lpFile, i.lpParameters) = (verb.as_ptr(), file.as_ptr(), args.as_ptr());
        if ShellExecuteExW(&mut i) == 0 || i.hProcess.is_null() { return false; }
        WaitForSingleObject(i.hProcess, 60_000);
        CloseHandle(i.hProcess);
    }
    true
}

/// Open a web page in the default browser.
pub fn open_url(url: &str) -> bool {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let op = wide(OsStr::new("open"));
    let file = wide(OsStr::new(url));
    let r = unsafe { ShellExecuteW(std::ptr::null_mut(), op.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
    r as isize > 32
}

/// Move files and folders to the Recycle Bin. Windows asks first when one is too big for the bin.
pub fn recycle(paths: &[PathBuf]) -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::{SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FOF_WANTNUKEWARNING, FO_DELETE, SHFILEOPSTRUCTW};
    let mut from: Vec<u16> = Vec::new();
    for p in paths.iter().filter(|p| p.exists()) { from.extend(p.as_os_str().encode_wide()); from.push(0); }
    if from.is_empty() { return Ok(()); }
    from.push(0);
    let mut op: SHFILEOPSTRUCTW = unsafe { std::mem::zeroed() };
    op.wFunc = FO_DELETE;
    op.pFrom = from.as_ptr();
    op.fFlags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI | FOF_WANTNUKEWARNING) as _;
    let r = unsafe { SHFileOperationW(&mut op) };
    if r != 0 { Err(format!("Windows couldn't move it to the Recycle Bin (error {r}). Something may have a file in it open.")) }
    else if op.fAnyOperationsAborted != 0 { Err("Moving it to the Recycle Bin was stopped.".into()) }
    else { Ok(()) }
}

/// The whole command line, as Windows passed it.
pub fn command_line() -> String {
    use windows_sys::Win32::System::Environment::GetCommandLineW;
    unsafe {
        let p = GetCommandLineW();
        if p.is_null() { return String::new(); }
        let mut n = 0;
        while *p.add(n) != 0 { n += 1; }
        String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
    }
}

/// Clean up after this process ends (a running exe and the web view's files can't be deleted from inside):
/// `trees` go with everything in them, `files` alone, and `dirs` only when they're empty by then.
pub fn clean_after_exit(trees: &[PathBuf], files: &[PathBuf], dirs: &[PathBuf]) {
    if trees.is_empty() && files.is_empty() && dirs.is_empty() { return; }
    // programs by their full path and Windows' own folder to work in: cmd would start a ping.exe that lies in the working
    // folder first. The paths go in as variables, so a % or & in a folder's name stays part of it
    let system = gacha_trust::windows_dir().join("System32");
    let mut line = format!("/d /v:off /c {} -n 6 127.0.0.1 >nul", system.join("ping.exe").display());
    let mut cmd = Command::new(system.join("cmd.exe"));
    let all = [("del /f /q", files), ("rmdir /s /q", trees), ("rmdir", dirs)];
    for (i, (verb, path)) in all.iter().flat_map(|(verb, list)| list.iter().map(move |p| (verb, p))).enumerate() {
        line += &format!(" & {verb} \"%GM_CLEAN_{i}%\"");
        cmd.env(format!("GM_CLEAN_{i}"), path);
    }
    let _ = cmd.raw_arg(line).current_dir(system).creation_flags(NO_WINDOW).spawn();
}

/// Total size of the files under `dir` (links aren't followed).
pub fn dir_size(dir: &Path) -> u64 {
    let Ok(rd) = std::fs::read_dir(dir) else { return 0 };
    rd.flatten().map(|e| match e.metadata() {
        Ok(m) if m.is_dir() => dir_size(&e.path()),
        Ok(m) => m.len(),
        Err(_) => 0,
    }).sum()
}

pub fn wide(s: &OsStr) -> Vec<u16> { s.encode_wide().chain(Some(0)).collect() }

/// F10 and Alt open Windows' keyboard menu, which stops the window's thread until a click: an install would seem to hang.
/// The same as src-tauri/src/keymenu.rs. Call it on the window's own thread.
pub fn no_key_menu(window: windows_sys::Win32::Foundation::HWND) {
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
    use windows_sys::Win32::UI::WindowsAndMessaging::WM_NCDESTROY;
    const ID: usize = 0x676d_6b6d;
    unsafe extern "system" fn quiet(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
        if asks_for_key_menu(msg, wp, lp) { return 0; }
        // SAFETY: the window and proc that were put in below, on the window's thread.
        unsafe {
            if msg == WM_NCDESTROY { RemoveWindowSubclass(h, Some(quiet), ID); }
            DefSubclassProc(h, msg, wp, lp)
        }
    }
    // SAFETY: a window that is gone makes the call fail.
    unsafe { SetWindowSubclass(window, Some(quiet), ID, 0); }
}
/// Alt+Space (the menu with Move and Close) is left alone.
fn asks_for_key_menu(msg: u32, wp: usize, lp: isize) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SC_KEYMENU, WM_SYSCOMMAND};
    msg == WM_SYSCOMMAND && wp as u32 & 0xfff0 == SC_KEYMENU && lp != b' ' as isize
}

/// Compare "1.2.3" style versions (a pre-release tag sorts before its release). Setup only asks whether two are the
/// same version: GitHub's Latest is what every copy should run, higher or lower (jobs.rs repair).
pub fn version_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let parse = |v: &str| {
        let v = v.trim().trim_start_matches('v');
        let (core, pre) = v.split_once('-').map_or((v, None), |(c, p)| (c, Some(p.to_string())));
        let nums: Vec<u64> = core.split('.').map(|n| n.parse().unwrap_or(0)).collect();
        (nums, pre)
    };
    let (an, ap) = parse(a);
    let (bn, bp) = parse(b);
    for i in 0..an.len().max(bn.len()) {
        let o = an.get(i).copied().unwrap_or(0).cmp(&bn.get(i).copied().unwrap_or(0));
        if o.is_ne() { return o; }
    }
    match (ap, bp) {
        (None, None) => std::cmp::Ordering::Equal,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (Some(_), None) => std::cmp::Ordering::Less,
        (Some(x), Some(y)) => x.cmp(&y),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::{RwLock, RwLockReadGuard};

    /// While Windows closes a program for this one (`close_app`), a program this one starts just then is closed too. So the
    /// tests that start programs hold this, and the one that closes some waits for them.
    static CLOSING: RwLock<()> = RwLock::new(());
    pub(crate) fn starts() -> RwLockReadGuard<'static, ()> { CLOSING.read().unwrap_or_else(|e| e.into_inner()) }

    /// This test program as the harmless gachamod.exe: it waits to be closed. On its own it does nothing.
    #[test]
    fn stand_in() { if std::env::var_os("GM_WAIT").is_some() { std::thread::sleep(std::time::Duration::from_secs(60)); } }

    #[test]
    fn only_the_gachamod_in_that_folder_is_closed() {
        let _alone = CLOSING.write().unwrap_or_else(|e| e.into_inner());
        let d = tempfile::tempdir().unwrap();
        let mut started: Vec<_> = ["one with a space", "два 二"].iter().map(|n| {
            let dir = d.path().join(n);
            std::fs::create_dir(&dir).unwrap();
            std::fs::copy(std::env::current_exe().unwrap(), dir.join(APP_EXE)).unwrap();
            let child = Command::new(dir.join(APP_EXE)).args(["--exact", "sys::tests::stand_in"]).env("GM_WAIT", "1").creation_flags(NO_WINDOW).spawn().unwrap();
            (dir, child)
        }).collect();
        std::thread::sleep(std::time::Duration::from_secs(1));
        assert!(running_in(&started[0].0) && running_in(&started[1].0));
        close_app(&started[1].0);
        assert!(started[1].1.wait().is_ok() && !running_in(&started[1].0));
        assert!(started[0].1.try_wait().unwrap().is_none(), "the other one runs on");
        started[0].1.kill().unwrap();
        started[0].1.wait().unwrap();
        close_app(&d.path().join("nothing here"));
    }

    #[test]
    fn a_folder_gachamod_was_uninstalled_from_isnt_an_install() {
        let d = tempfile::tempdir().unwrap();
        let (game, own) = (d.path().join("A Game"), d.path().join("own"));
        for p in [&game, &own] { std::fs::create_dir(p).unwrap(); }
        std::fs::write(own.join(APP_EXE), b"MZ").unwrap();
        assert_eq!(still_there(None, Some(game.clone())), None, "only NSIS's memory of it");
        assert_eq!(still_there(None, Some(own.clone())), Some(own.clone()));
        assert_eq!(still_there(Some(game.clone()), Some(own)), Some(game), "with its exe gone it's for Repair");
        assert_eq!(still_there(None, None), None);
    }

    #[test]
    fn cleaning_up_takes_folder_names_as_they_are() {
        let d = tempfile::tempdir().unwrap();
        let trees: Vec<PathBuf> = ["with a space", "%PATH% & more", "Имя 名前 ^!"].iter().map(|n| d.path().join(n)).collect();
        for t in &trees { std::fs::create_dir_all(t.join("sub")).unwrap(); std::fs::write(t.join("sub").join("a.txt"), b"a").unwrap(); }
        let (file, full, empty) = (d.path().join("100%.exe"), d.path().join("full"), d.path().join("empty"));
        std::fs::write(&file, b"a").unwrap();
        for p in [&full, &empty] { std::fs::create_dir(p).unwrap(); }
        std::fs::write(full.join("keep.txt"), b"keep").unwrap();
        clean_after_exit(&trees, &[file.clone()], &[full.clone(), empty.clone()]);
        for _ in 0..60 { if !empty.exists() { break; } std::thread::sleep(std::time::Duration::from_millis(500)); }
        assert!(trees.iter().all(|t| !t.exists()) && !file.exists() && !empty.exists());
        assert!(full.join("keep.txt").exists(), "a folder that isn't empty stays");
    }

    #[test]
    fn f10_and_alt_dont_stop_the_window() {
        const COMMAND: u32 = 0x0112;
        // F10 and Alt alone, Alt with a letter, and with Windows' own low bits set
        assert!(asks_for_key_menu(COMMAND, 0xF100, 0));
        assert!(asks_for_key_menu(COMMAND, 0xF100, b'f' as isize));
        assert!(asks_for_key_menu(COMMAND, 0xF103, 0));
        // Alt+Space, minimizing, closing, moving, and other messages stay
        assert!(!asks_for_key_menu(COMMAND, 0xF100, b' ' as isize));
        for other in [0xF020, 0xF060, 0xF010, 0xF090] { assert!(!asks_for_key_menu(COMMAND, other, 0)); }
        assert!(!asks_for_key_menu(0x0010, 0xF100, 0));
    }
}
