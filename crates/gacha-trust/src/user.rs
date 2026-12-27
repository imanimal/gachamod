use crate::wide;
use std::path::Path;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};

/// This program runs as administrator.
pub fn elevated() -> bool {
    use windows_sys::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    // SAFETY: the token is checked before use and closed; the current-process handle is a constant that needs no
    // close; the out pointers are live locals of the size passed.
    unsafe {
        let mut token = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 { return false; }
        let mut e = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut n = 0u32;
        let got = GetTokenInformation(token, TokenElevation, &mut e as *mut TOKEN_ELEVATION as *mut _, std::mem::size_of::<TOKEN_ELEVATION>() as u32, &mut n) != 0;
        CloseHandle(token);
        got && e.TokenIsElevated != 0
    }
}

/// A program that `start_as_user` started.
pub struct AsUser(HANDLE);

impl AsUser {
    /// Wait until it ends. Its exit code.
    pub fn wait(self) -> i32 {
        use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE};
        let mut code = 1u32;
        // SAFETY: the handle is open until `drop`; the out pointer is a live local.
        unsafe {
            WaitForSingleObject(self.0, INFINITE);
            GetExitCodeProcess(self.0, &mut code);
        }
        code as i32
    }
}

impl Drop for AsUser {
    // SAFETY: the handle CreateProcessWithTokenW gave, closed once.
    fn drop(&mut self) { unsafe { CloseHandle(self.0); } }
}

/// From a program running as administrator, start `exe` as the signed-in user, not as administrator: with a copy of the
/// desktop shell's (Explorer's) rights. This is how gachamod's NSIS installer starts gachamod after an update (Tauri's
/// nsis_tauri_utils RunAsUser). `args` go in as they are. Its folder is the working folder.
pub fn start_as_user(exe: &Path, args: &str) -> Result<AsUser, String> {
    use windows_sys::Win32::Security::{DuplicateTokenEx, SecurityImpersonation, TokenPrimary, TOKEN_ADJUST_DEFAULT, TOKEN_ADJUST_SESSIONID, TOKEN_ASSIGN_PRIMARY, TOKEN_DUPLICATE, TOKEN_QUERY};
    use windows_sys::Win32::System::Threading::{CreateProcessWithTokenW, OpenProcess, OpenProcessToken, PROCESS_INFORMATION, PROCESS_QUERY_INFORMATION, STARTUPINFOW};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetShellWindow, GetWindowThreadProcessId};
    let dir = exe.parent().ok_or("The program has no folder")?;
    let app = wide(exe);
    let cwd = wide(dir);
    // the command line has to be writable
    let mut line = wide(format!("\"{}\" {args}", exe.display()));
    let fail = |what: &str| format!("Couldn't {what}: {}", std::io::Error::last_os_error());
    // SAFETY: every handle is checked before use and closed once; the strings are NUL-ended and outlive the calls; the
    // structs are zeroed C structs of the size Windows expects.
    unsafe {
        let shell = GetShellWindow();
        if shell.is_null() { return Err("There's no desktop to start it from.".into()); }
        let mut pid = 0u32;
        GetWindowThreadProcessId(shell, &mut pid);
        if pid == 0 { return Err(fail("find the desktop")); }
        let proc = OpenProcess(PROCESS_QUERY_INFORMATION, 0, pid);
        if proc.is_null() { return Err(fail("open the desktop")); }
        let mut token: HANDLE = std::ptr::null_mut();
        let opened = OpenProcessToken(proc, TOKEN_DUPLICATE, &mut token) != 0;
        let err = fail("read the desktop's rights");
        CloseHandle(proc);
        if !opened { return Err(err); }
        let mut user: HANDLE = std::ptr::null_mut();
        let access = TOKEN_QUERY | TOKEN_DUPLICATE | TOKEN_ASSIGN_PRIMARY | TOKEN_ADJUST_DEFAULT | TOKEN_ADJUST_SESSIONID;
        let copied = DuplicateTokenEx(token, access, std::ptr::null(), SecurityImpersonation, TokenPrimary, &mut user) != 0;
        let err = fail("copy the desktop's rights");
        CloseHandle(token);
        if !copied { return Err(err); }
        let mut si: STARTUPINFOW = std::mem::zeroed();
        si.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
        let mut pi: PROCESS_INFORMATION = std::mem::zeroed();
        let ok = CreateProcessWithTokenW(user, 0, app.as_ptr(), line.as_mut_ptr(), 0, std::ptr::null(), cwd.as_ptr(), &si, &mut pi) != 0;
        let err = fail("start it");
        CloseHandle(user);
        if !ok { return Err(err); }
        CloseHandle(pi.hThread);
        Ok(AsUser(pi.hProcess))
    }
}
