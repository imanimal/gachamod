//! Reaching the gachamod that runs, and starting it when none does.
use crate::protocol::{Ask, Say, LONGEST};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Start with no window (src-tauri background.rs `BACKGROUND_ARG`).
const BACKGROUND: &str = "--background";
/// A start on a slow PC, until gachamod listens.
const START: Duration = Duration::from_secs(60);

pub const AS_ADMIN: &str = "gachamod runs as administrator, so this terminal (or your chatbot's app) has to as well. In gachamod, open Settings, AI helper, press Open next to Open a terminal as administrator, and start your chatbot there. Or close this, right-click the icon, pick Run as administrator, and try again. Or turn off Run as administrator in gachamod's Settings, Launch options, and open gachamod again";

/// Why nothing could be asked.
#[derive(Debug)]
pub enum No {
    /// It runs as administrator and this doesn't.
    Admin,
    Text(String),
}

#[cfg(windows)]
type Line = std::fs::File;
#[cfg(not(windows))]
type Line = std::os::unix::net::UnixStream;

/// Send `ask` and hand every line of the answer to `hear`, the last one too.
pub fn ask(address: &str, start: bool, ask: &Ask, hear: impl FnMut(Say)) -> Result<(), No> {
    let line = reach(address, start)?;
    talk(line, ask, hear).map_err(|e| No::Text(format!("gachamod stopped answering ({e}). What you asked for may be done anyway: check with gachamod-cli status")))
}

fn talk(line: Line, ask: &Ask, mut hear: impl FnMut(Say)) -> io::Result<()> {
    let mut out = &line;
    out.write_all(format!("{}\n", serde_json::to_string(ask)?).as_bytes())?;
    out.flush()?;
    let mut lines = BufReader::new(&line);
    loop {
        let mut text = String::new();
        if lines.by_ref().take(LONGEST as u64).read_line(&mut text)? == 0 { return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "it closed")); }
        let said: Say = serde_json::from_str(&text)?;
        let last = said.last();
        hear(said);
        if last { return Ok(()); }
    }
}

enum Tried { Open(Line), Nobody, Busy, Admin, Other(io::Error) }

fn reach(address: &str, start: bool) -> Result<Line, No> {
    let mut started: Option<Instant> = None;
    let began = Instant::now();
    loop {
        match open(address) {
            Tried::Open(l) => return Ok(l),
            Tried::Admin => return Err(No::Admin),
            Tried::Other(e) => return Err(No::Text(format!("Couldn't reach gachamod: {e}"))),
            Tried::Busy if began.elapsed() < START => {}
            Tried::Busy => return Err(No::Text("gachamod is busy with other commands. Try again in a moment".into())),
            Tried::Nobody => match started {
                None if !start => return Err(No::Text("gachamod isn't running".into())),
                None => { launch()?; started = Some(Instant::now()); }
                Some(at) if at.elapsed() > START => return Err(No::Text("gachamod didn't start within a minute. Open it yourself, then try again".into())),
                Some(_) => {}
            },
        }
        std::thread::sleep(Duration::from_millis(80));
    }
}

/// The gachamod this program belongs to: the one in the same folder. An AppImage is started again as a whole.
fn app() -> Result<PathBuf, No> {
    #[cfg(not(windows))]
    if let Some(p) = std::env::var_os("APPIMAGE").filter(|v| !v.is_empty()) { return Ok(p.into()); }
    let me = std::env::current_exe().map_err(|e| No::Text(format!("Couldn't tell where gachamod-cli is: {e}")))?;
    let app = me.with_file_name(if cfg!(windows) { "gachamod.exe" } else { "gachamod" });
    if app.is_file() { Ok(app) } else { Err(No::Text(format!("gachamod isn't running, and it isn't next to gachamod-cli ({}). Open gachamod, then try again", folder(&me)))) }
}
fn folder(p: &Path) -> String { p.parent().unwrap_or(p).display().to_string() }

fn launch() -> Result<(), No> {
    let app = app()?;
    eprintln!("Starting gachamod in the background");
    let mut c = Command::new(&app);
    c.arg(BACKGROUND).current_dir(app.parent().unwrap_or(Path::new("."))).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    spawn(&mut c).map_err(|e| if needs_admin(&e) { No::Admin } else { No::Text(format!("Couldn't start gachamod: {e}")) })
}

#[cfg(not(windows))]
mod os {
    use super::*;
    use std::os::unix::process::CommandExt;

    pub fn open(address: &str) -> Tried {
        match Line::connect(address) {
            Ok(l) => Tried::Open(l),
            // nobody there, or a socket left over from one that was killed
            Err(e) if matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused) => Tried::Nobody,
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied => Tried::Admin,
            Err(e) => Tried::Other(e),
        }
    }
    /// In a group of its own, so Ctrl+C here doesn't close it.
    pub fn spawn(c: &mut Command) -> io::Result<()> { c.process_group(0).spawn().map(drop) }
    pub fn needs_admin(_: &io::Error) -> bool { false }
}

#[cfg(windows)]
mod os {
    use super::*;
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use std::os::windows::process::CommandExt;
    use windows_sys::Win32::Foundation::{CloseHandle, LocalFree, SetHandleInformation, ERROR_ACCESS_DENIED, ERROR_ELEVATION_REQUIRED, ERROR_FILE_NOT_FOUND, ERROR_PIPE_BUSY, HANDLE, HANDLE_FLAG_INHERIT};
    use windows_sys::Win32::Security::Authorization::{ConvertSidToStringSidW, GetSecurityInfo, SE_KERNEL_OBJECT};
    use windows_sys::Win32::Security::{EqualSid, GetTokenInformation, TokenOwner, TokenUser, OWNER_SECURITY_INFORMATION, PSID, TOKEN_INFORMATION_CLASS, TOKEN_OWNER, TOKEN_QUERY, TOKEN_USER};
    use windows_sys::Win32::Storage::FileSystem::SECURITY_IDENTIFICATION;
    use windows_sys::Win32::System::Pipes::WaitNamedPipeW;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken, CREATE_BREAKAWAY_FROM_JOB, CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW};

    fn failed_with(e: &io::Error, code: u32) -> bool { e.raw_os_error() == Some(code as i32) }

    pub fn open(address: &str) -> Tried {
        // whoever is at the other end may see who asks, never act as them
        match std::fs::OpenOptions::new().read(true).write(true).security_qos_flags(SECURITY_IDENTIFICATION).open(address) {
            Ok(l) if !ours(&l) => Tried::Other(io::Error::new(io::ErrorKind::PermissionDenied, "another user's program answers in its place")),
            Ok(l) => Tried::Open(l),
            Err(e) if failed_with(&e, ERROR_FILE_NOT_FOUND) => Tried::Nobody,
            Err(e) if failed_with(&e, ERROR_ACCESS_DENIED) => Tried::Admin,
            Err(e) if failed_with(&e, ERROR_PIPE_BUSY) => {
                let name: Vec<u16> = address.encode_utf16().chain([0]).collect();
                unsafe { WaitNamedPipeW(name.as_ptr(), 1000) };
                Tried::Busy
            }
            Err(e) => Tried::Other(e),
        }
    }

    /// What Windows says about this program's user, as the bytes it fills in (kept aligned for the struct in them).
    fn about_me(what: TOKEN_INFORMATION_CLASS) -> io::Result<Vec<usize>> {
        unsafe {
            let mut token: HANDLE = std::ptr::null_mut();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 { return Err(io::Error::last_os_error()); }
            let mut size = 0;
            GetTokenInformation(token, what, std::ptr::null_mut(), 0, &mut size);
            let mut buf = vec![0usize; (size as usize).div_ceil(std::mem::size_of::<usize>()).max(1)];
            let ok = GetTokenInformation(token, what, buf.as_mut_ptr().cast(), size, &mut size);
            let e = io::Error::last_os_error();
            CloseHandle(token);
            if ok == 0 { Err(e) } else { Ok(buf) }
        }
    }

    /// These tests run as administrator, so nothing here is out of their reach.
    #[cfg(test)]
    pub fn elevated() -> bool { about_me(windows_sys::Win32::Security::TokenElevation).unwrap()[0] as u32 != 0 }

    /// The user's id as Windows writes it ("S-1-5-21-...").
    pub fn user() -> io::Result<String> {
        let me = about_me(TokenUser)?;
        unsafe {
            let sid = (*me.as_ptr().cast::<TOKEN_USER>()).User.Sid;
            let mut text = std::ptr::null_mut();
            if ConvertSidToStringSidW(sid, &mut text) == 0 { return Err(io::Error::last_os_error()); }
            let len = (0..).take_while(|i| *text.add(*i) != 0).count();
            let out = String::from_utf16_lossy(std::slice::from_raw_parts(text, len));
            LocalFree(text.cast());
            Ok(out)
        }
    }

    /// The pipe was made by this user, not by somebody else on this PC who took the name first. What an administrator's
    /// program makes can belong to the administrators, which is what this one's would belong to as well then.
    fn ours(line: &Line) -> bool {
        let (Ok(user), Ok(owner)) = (about_me(TokenUser), about_me(TokenOwner)) else { return false };
        unsafe {
            let (mut sid, mut all): (PSID, _) = (std::ptr::null_mut(), std::ptr::null_mut());
            let none = std::ptr::null_mut();
            if GetSecurityInfo(line.as_raw_handle().cast(), SE_KERNEL_OBJECT, OWNER_SECURITY_INFORMATION, &mut sid, none, none.cast(), none.cast(), &mut all) != 0 { return false; }
            let same = !sid.is_null() && (EqualSid(sid, (*user.as_ptr().cast::<TOKEN_USER>()).User.Sid) != 0 || EqualSid(sid, (*owner.as_ptr().cast::<TOKEN_OWNER>()).Owner) != 0);
            LocalFree(all.cast());
            same
        }
    }

    pub fn spawn(c: &mut Command) -> io::Result<()> {
        // a chatbot reads what this program prints until the pipe closes: gachamod must not get that pipe and keep it open
        for h in [io::stdin().as_raw_handle(), io::stdout().as_raw_handle(), io::stderr().as_raw_handle()] {
            unsafe { SetHandleInformation(h.cast(), HANDLE_FLAG_INHERIT, 0) };
        }
        // out of the chatbot's job, which would close gachamod with the chat. Not every job lets a program out
        let flags = CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP;
        match c.creation_flags(flags | CREATE_BREAKAWAY_FROM_JOB).spawn() {
            Err(e) if failed_with(&e, ERROR_ACCESS_DENIED) => c.creation_flags(flags).spawn().map(drop),
            r => r.map(drop),
        }
    }
    pub fn needs_admin(e: &io::Error) -> bool { failed_with(e, ERROR_ELEVATION_REQUIRED) }
}

use os::{needs_admin, open, spawn};
#[cfg(windows)]
pub use os::user;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{address, VERSION};

    #[test]
    fn nobody_there_is_said_without_starting_anything() {
        let at = address(Some(Path::new("a sandbox nobody started"))).unwrap();
        let ask_ = Ask { v: VERSION, verb: "status".into(), args: vec![], opts: Default::default() };
        assert!(matches!(ask(&at, false, &ask_, |_| {}), Err(No::Text(t)) if t == "gachamod isn't running"));
    }

    #[cfg(windows)]
    mod pipes {
        use super::*;
        use std::os::windows::io::{AsRawHandle, FromRawHandle};
        use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
        use windows_sys::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
        use windows_sys::Win32::System::Pipes::{ConnectNamedPipe, CreateNamedPipeW};

        fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

        /// A pipe with the rights gachamod gives it (rights.rs), as administrator or not.
        fn pipe(name: &str, admin: bool) -> std::fs::File {
            let h = crate::rights::with(admin, |sa| unsafe { CreateNamedPipeW(wide(name).as_ptr(), PIPE_ACCESS_DUPLEX, 0, 1, 4096, 4096, 0, sa.cast()) }).unwrap();
            assert!(h != INVALID_HANDLE_VALUE, "{}", io::Error::last_os_error());
            unsafe { std::fs::File::from_raw_handle(h.cast()) }
        }
        fn name(what: &str) -> String { format!(r"\\.\pipe\gachamod-cli-test-{what}-{}", std::process::id()) }
        fn status() -> Ask { Ask { v: VERSION, verb: "status".into(), args: vec![], opts: Default::default() } }

        /// Somebody who answers one ask with these lines and goes away, once they're read (`politely`) or right after.
        fn answers(name: &str, with: &'static str, politely: bool) -> std::thread::JoinHandle<String> {
            let mut p = pipe(name, false);
            std::thread::spawn(move || {
                unsafe { ConnectNamedPipe(p.as_raw_handle().cast(), std::ptr::null_mut()) };
                let mut line = String::new();
                BufReader::new(&p).read_line(&mut line).unwrap();
                p.write_all(with.as_bytes()).unwrap();
                if politely { let _ = p.read(&mut [0; 8]); } else { std::thread::sleep(Duration::from_millis(200)); }
                line
            })
        }

        #[test]
        fn an_ask_goes_over_and_every_line_comes_back() {
            let at = name("talk");
            let server = answers(&at, "{\"say\":\"note\",\"text\":\"40%\"}\n{\"say\":\"done\",\"text\":\"Fine\",\"data\":null}\n", true);
            let mut heard = Vec::new();
            ask(&at, false, &status(), |s| heard.push(s)).unwrap();
            assert_eq!(heard, vec![Say::Note { text: "40%".into() }, Say::Done { text: "Fine".into(), data: serde_json::Value::Null }]);
            assert_eq!(crate::protocol::read_ask(&server.join().unwrap()).unwrap(), status());
        }

        #[test]
        fn an_answer_that_breaks_off_is_no_answer() {
            let at = name("breaks");
            let server = answers(&at, "{\"say\":\"note\",\"text\":\"40%\"}\n", false);
            assert!(matches!(ask(&at, false, &status(), |_| {}), Err(No::Text(t)) if t.starts_with("gachamod stopped answering") && t.contains("may be done anyway")));
            server.join().unwrap();
            assert!(matches!(open(&at), Tried::Nobody));
        }

        /// gachamod as administrator: Windows says no to a program that isn't, to reading as well, and the person hears
        /// what to do. Nothing is started in its place.
        #[test]
        fn a_gachamod_as_administrator_is_out_of_reach_and_says_why() {
            if os::elevated() { return eprintln!("these tests run as administrator, skipping"); }
            let at = name("rights");
            let _p = pipe(&at, true);
            assert!(matches!(open(&at), Tried::Admin));
            assert_eq!(std::fs::File::open(&at).unwrap_err().raw_os_error(), Some(5));
            assert!(matches!(ask(&at, true, &status(), |_| panic!("it answered")), Err(No::Admin)));
            assert!(AS_ADMIN.starts_with("gachamod runs as administrator") && AS_ADMIN.contains("pick Run as administrator"));
        }

        #[test]
        fn the_user_has_a_windows_id() { assert!(user().unwrap().starts_with("S-1-")); }
    }
}
