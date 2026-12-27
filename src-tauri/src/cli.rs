//! gachamod's end of the command line (crates/gachamod-cli, docs/cli.md): a named pipe for the user who runs gachamod,
//! and the way from there to the window's page, which does the work (src/cli/). The page has what the backend's commands
//! don't: Undo, turning a mod on once it's in, GameBanana, and the checks before Play. So what's typed goes through the
//! same code as a click, and shows in the window at once.
//!
//! - No window: the page is made hidden, as for a quickstart (background.rs), and closed again half an hour after the
//!   last command. Until then Undo knows what was done.
//! - The pipe lets in only this user and administrators, and only administrators while gachamod runs as one
//!   (gachamod_cli::rights; docs/security.md says why nothing smaller is let through). Never loosen that.
//!
//! Owner: SYSTEM area.
use crate::background;
use gachamod_cli::protocol::{self, Ask, Say};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};

/// To the page: one thing to do {id, verb, args, opts}, and whoever asked is gone {id}.
const ASK: &str = "cli-ask";
const GONE: &str = "cli-gone";

/// The page has this long to load.
const PAGE: Duration = Duration::from_secs(60);
/// A page made for the command line closes this long after the last command.
const KEPT: Duration = Duration::from_secs(30 * 60);
/// Somebody who connects says what they want within this.
const FIRST_LINE: Duration = Duration::from_secs(10);

#[derive(Default)]
pub struct Cli {
    next: AtomicU64,
    /// What the page works on, by id. The bool: it was handed to the page.
    asks: Mutex<HashMap<u64, (UnboundedSender<Say>, bool)>>,
    /// The page listens.
    ready: AtomicBool,
    /// The last time something was asked or answered.
    last: Mutex<Option<Instant>>,
    /// A thread waits to close the page.
    closing: AtomicBool,
}

fn st(app: &AppHandle) -> tauri::State<'_, Cli> { app.state::<Cli>() }
fn lk<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

pub fn busy(app: &AppHandle) -> bool { !lk(&st(app).asks).is_empty() }

/// Before the page or gachamod goes away: wait for what the command line asked for, half an hour at most. Not on the
/// window's own thread.
pub fn wait_quiet(app: &AppHandle) {
    let from = Instant::now();
    while busy(app) && from.elapsed() < KEPT { std::thread::sleep(Duration::from_millis(200)); }
}

/// The page is gone, or loads again: it can't answer what it was working on.
pub fn page_gone(app: &AppHandle) {
    let Some(cli) = app.try_state::<Cli>() else { return };
    cli.ready.store(false, Ordering::SeqCst);
    let lost: Vec<_> = { let mut a = lk(&cli.asks); let ids: Vec<u64> = a.iter().filter(|(_, v)| v.1).map(|(k, _)| *k).collect(); ids.iter().filter_map(|id| a.remove(id)).collect() };
    for (to, _) in lost { let _ = to.send(Say::failed("closed", "gachamod's window closed before that was done. See what happened with gachamod-cli status")); }
}

// ── the pipe ──

/// Listen for as long as gachamod runs.
pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let at = match protocol::address(gacha_core::sandbox::root().as_deref()) { Ok(a) => a, Err(e) => return gacha_core::logs::warn(format!("The command line can't be reached: {e}")) };
        // a copy that is closing for a restart may still have the name
        for n in 0..30 {
            match listen(&app, &at).await {
                Ok(()) => return,
                Err(e) if n == 29 => gacha_core::logs::warn(format!("The command line can't be reached: {e}")),
                Err(_) => tokio::time::sleep(Duration::from_secs(1)).await,
            }
        }
    });
}

/// One end of the pipe for one caller. `first`: nobody else has the name yet, or it fails. `admin`: gachamod runs as
/// administrator, so nobody else gets in.
#[cfg(windows)]
fn door(at: &str, first: bool, admin: bool) -> std::io::Result<tokio::net::windows::named_pipe::NamedPipeServer> {
    let mut o = tokio::net::windows::named_pipe::ServerOptions::new();
    o.first_pipe_instance(first).reject_remote_clients(true);
    // the rights are there for the length of the call, which is all it needs
    gachamod_cli::rights::with(admin, |rights| unsafe { o.create_with_security_attributes_raw(at, rights) })?
}

#[cfg(windows)]
async fn listen(app: &AppHandle, at: &str) -> std::io::Result<()> {
    let admin = gacha_core::devtools::self_elevated();
    let mut waits = door(at, true, admin)?;
    loop {
        let came = waits.connect().await;
        let taken = std::mem::replace(&mut waits, door(at, false, admin)?);
        if came.is_ok() { tauri::async_runtime::spawn(talk(app.clone(), taken)); }
    }
}

#[cfg(not(windows))]
async fn listen(app: &AppHandle, at: &str) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    // one is left over when gachamod was killed. Somebody who answers there is another gachamod
    if tokio::net::UnixStream::connect(at).await.is_ok() { return Err(std::io::Error::new(std::io::ErrorKind::AddrInUse, "another gachamod listens already")); }
    let _ = std::fs::remove_file(at);
    let waits = tokio::net::UnixListener::bind(at)?;
    std::fs::set_permissions(at, std::fs::Permissions::from_mode(0o600))?;
    loop {
        if let Ok((taken, _)) = waits.accept().await { tauri::async_runtime::spawn(talk(app.clone(), taken)); }
    }
}

/// One command: handed to the page, and its answer back.
async fn talk<S: AsyncRead + AsyncWrite + Send>(app: AppHandle, line: S) {
    let id = converse(line, |ask, tell| {
        let id = st(&app).next.fetch_add(1, Ordering::SeqCst) + 1;
        lk(&st(&app).asks).insert(id, (tell, false));
        let app = app.clone();
        tauri::async_runtime::spawn(async move { hand_over(&app, id, ask).await; });
        id
    }).await;
    if let Some(id) = id { if lk(&st(&app).asks).remove(&id).is_some() { let _ = app.emit_to("main", GONE, serde_json::json!({ "id": id })); } }
    *lk(&st(&app).last) = Some(Instant::now());
}

/// Read one line, give it to `take` when it's something gachamod understands, and write back what comes until the last
/// answer or until the caller is gone. What `take` called it, or None when it never got that far.
async fn converse<S: AsyncRead + AsyncWrite + Send>(line: S, take: impl FnOnce(Ask, UnboundedSender<Say>) -> u64) -> Option<u64> {
    let (from, mut to) = tokio::io::split(line);
    let mut from = BufReader::new(from.take(protocol::LONGEST as u64));
    let mut text = String::new();
    if !matches!(tokio::time::timeout(FIRST_LINE, from.read_line(&mut text)).await, Ok(Ok(n)) if n > 0) { return None; }
    let (tell, mut said) = unbounded_channel();
    let id = match protocol::read_ask(&text) {
        Err(no) => { let _ = tell.send(no); None }
        Ok(ask) => Some(take(ask, tell.clone())),
    };
    drop(tell);
    let mut more = [0u8; 64];
    loop {
        tokio::select! {
            s = said.recv() => {
                let Some(s) = s else { break };
                if to.write_all(s.line().as_bytes()).await.is_err() || to.flush().await.is_err() { break; }
                // the other end reads it, then closes
                if s.last() { let _ = tokio::time::timeout(Duration::from_secs(5), from.read(&mut more)).await; break; }
            }
            // Ctrl+C, or the terminal was closed. What was started goes on, but nobody waits for it any more
            n = from.read(&mut more) => if !matches!(n, Ok(n) if n > 0) { break },
        }
    }
    id
}

/// To the page, once there is one that listens.
async fn hand_over(app: &AppHandle, id: u64, ask: Ask) {
    let from = Instant::now();
    let mut told = false;
    while !st(app).ready.load(Ordering::SeqCst) {
        if from.elapsed() > PAGE {
            let asked = lk(&st(app).asks).remove(&id);
            if let Some((to, _)) = asked { let _ = to.send(Say::failed("closed", "gachamod's window didn't get ready within a minute. Open gachamod and look at what it shows, then try again")); }
            return;
        }
        background::page_unseen(app);
        if !told && from.elapsed() > Duration::from_secs(2) {
            told = true;
            say(app, id, Say::Note { text: "Waiting for gachamod to get ready".into() });
        }
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
    // marked as handed over in the same moment as it's checked, so a page that goes away right then still says so
    let cli = st(app);
    match lk(&cli.asks).get_mut(&id) { Some(a) => a.1 = true, None => return }
    let _ = app.emit_to("main", ASK, serde_json::json!({ "id": id, "verb": ask.verb, "args": ask.args, "opts": ask.opts }));
}

fn say(app: &AppHandle, id: u64, what: Say) {
    let last = what.last();
    let cli = st(app);
    let mut asks = lk(&cli.asks);
    if let Some((to, _)) = asks.get(&id) { let _ = to.send(what); }
    if last { asks.remove(&id); }
}

/// The page was made only for the command line: it goes again once nothing was asked for a while. Undo goes with it.
pub fn close_later(app: &AppHandle) {
    let cli = st(app);
    *lk(&cli.last) = Some(Instant::now());
    if cli.closing.swap(true, Ordering::SeqCst) { return; }
    let app = app.clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(20));
            // somebody opened the window meanwhile, or it's gone already
            if !background::unseen(&app) { break; }
            if !busy(&app) && lk(&st(&app).last).is_none_or(|t| t.elapsed() > KEPT) { background::unseen_done(&app); break; }
        }
        st(&app).closing.store(false, Ordering::SeqCst);
    });
}

// ── commands ──

/// The page listens from now on. A page that loaded again doesn't know what the one before it was doing.
#[tauri::command]
pub fn cli_ready(app: AppHandle, window: tauri::WebviewWindow) {
    if window.label() != "main" { return; }
    page_gone(&app);
    st(&app).ready.store(true, Ordering::SeqCst);
}

/// What the page has to say about one ask: how far it is, or the answer.
#[tauri::command]
pub fn cli_say(app: AppHandle, id: u64, say: Say) { self::say(&app, id, say); }

/// The command line for Settings: how to run it, and the instructions for a chatbot with that in them.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CliInfo {
    /// As it's typed: the program's full path in quotes.
    run: String,
    /// The program isn't there (somebody moved gachamod.exe out of its folder).
    missing: bool,
    guide: String,
    /// "gachamod-cli" works in every terminal. None where gachamod can't change that.
    on_path: Option<bool>,
    /// gachamod runs as administrator, now or from its next start: the terminal has to as well.
    admin: bool,
}

/// The folder gachamod runs from, and the program in it.
fn program() -> gacha_core::Result<(PathBuf, PathBuf)> {
    let me = std::env::current_exe()?;
    Ok((me.parent().map(PathBuf::from).unwrap_or_default(), me.with_file_name(if cfg!(windows) { "gachamod-cli.exe" } else { "gachamod-cli" })))
}

#[tauri::command]
pub async fn cli_info() -> gacha_core::Result<CliInfo> {
    let (dir, exe) = program()?;
    // an AppImage has no folder to type a path to: the file itself runs the command line (main.rs)
    let image = std::env::var("APPIMAGE").ok().filter(|p| cfg!(not(windows)) && !p.is_empty());
    let run = image.as_ref().map_or_else(|| format!("\"{}\"", exe.display()), |p| format!("\"{p}\" cli"));
    Ok(CliInfo { guide: gachamod_cli::texts::guide(&run), missing: image.is_none() && !exe.is_file(), on_path: cfg!(windows).then(|| gachamod_cli::path::is_on(&dir)), admin: gacha_core::devtools::self_elevated() || gacha_core::devtools::always_admin(), run })
}

/// Put the program's folder on the user's PATH, or take it off. Whether it's there now.
#[tauri::command]
pub async fn cli_set_path(on: bool) -> gacha_core::Result<bool> {
    gacha_core::sandbox::refuse("This is a sandbox copy for testing, so it doesn't change your PATH")?;
    let (dir, _) = program()?;
    crate::state::blocking(move || {
        gachamod_cli::path::set(&dir, on).map_err(|e| gacha_core::Error::Invalid(format!("Couldn't change your PATH: {e}")))?;
        Ok(gachamod_cli::path::is_on(&dir))
    }).await
}

/// A terminal with gachamod's own rights: the way in for a chatbot while gachamod runs as administrator. A player's
/// press opens it, never `call` or an extension.
#[tauri::command]
pub async fn cli_terminal() -> gacha_core::Result<()> {
    gacha_core::sandbox::refuse("This is a sandbox copy for testing, so it doesn't open a terminal")?;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
        let (dir, _) = program()?;
        terminal(&dir).creation_flags(CREATE_NEW_CONSOLE).spawn().map_err(|e| gacha_core::Error::Invalid(format!("Couldn't open a terminal: {e}")))?;
    }
    Ok(())
}

/// Windows' own cmd, by its full path and without the commands a player's registry adds to it. Not PowerShell: as Windows
/// comes, that refuses the scripts Claude Code and Codex start with.
#[cfg(windows)]
fn terminal(dir: &std::path::Path) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let mut c = std::process::Command::new(gacha_trust::windows_dir().join(r"System32\cmd.exe"));
    c.raw_arg(r#"/d /k "title gachamod-cli& echo gachamod-cli works in this window. Start your chatbot here, or type gachamod-cli help.""#);
    let mut path: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    path.push(dir.into());
    if let Ok(p) = std::env::join_paths(path) { c.env("PATH", p); }
    if let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from).filter(|p| p.is_dir()) { c.current_dir(home); }
    c
}

/// Every command of the backend with its arguments, for `gachamod-cli commands` (build.rs reads them out of the source).
#[tauri::command]
pub fn cli_commands() -> serde_json::Value { serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/commands.json"))).unwrap_or_default() }

#[cfg(test)]
mod tests {
    use super::*;

    /// The guide names every game gachamod keeps on its first page (the ones with a loader of their own), by its id.
    #[test]
    fn the_guide_knows_the_games() {
        let guide = gachamod_cli::texts::guide("gachamod-cli");
        let line = guide.lines().skip_while(|l| !l.contains("--game picks the game")).take(3).collect::<Vec<_>>().join(" ");
        for g in gacha_core::games::GAMES.iter().filter(|g| g.xxmi || g.paks()) { assert!(line.split([' ', ',', ':', '.']).any(|w| w == g.id), "{} isn't in: {line}", g.id); }
        // and none that isn't a game
        for id in line.split(": ").nth(1).unwrap().split(", or").next().unwrap().split(", ") { assert!(gacha_core::games::def(id).is_some(), "{id}"); }
    }

    /// Ask over a line that isn't a pipe: what the caller hears, and what was handed on.
    fn heard(sent: &str, answers: Vec<Say>) -> (Vec<Say>, Option<Ask>) {
        tauri::async_runtime::block_on(async {
            let (here, there) = tokio::io::duplex(64 * 1024);
            let mut got = None;
            let served = converse(there, |ask, tell| { got = Some(ask); for a in answers { let _ = tell.send(a); } 7 });
            let asked = async {
                let (from, mut to) = tokio::io::split(here);
                to.write_all(sent.as_bytes()).await.unwrap();
                let (mut lines, mut out) = (BufReader::new(from).lines(), Vec::new());
                while let Ok(Some(l)) = lines.next_line().await {
                    let s: Say = serde_json::from_str(&l).unwrap();
                    let last = s.last();
                    out.push(s);
                    if last { break; }
                }
                out
            };
            let (id, out) = tokio::join!(served, asked);
            assert_eq!(id, got.as_ref().map(|_| 7));
            (out, got)
        })
    }

    #[test]
    fn a_caller_gets_every_line_up_to_the_last() {
        let ask = Ask { v: protocol::VERSION, verb: "mods off".into(), args: vec!["Ellen".into()], opts: Default::default() };
        let done = Say::Done { text: "Turned off Ellen".into(), data: serde_json::Value::Null };
        let (out, got) = heard(&format!("{}\n", serde_json::to_string(&ask).unwrap()), vec![Say::Note { text: "40%".into() }, done.clone(), Say::Note { text: "never sent".into() }]);
        assert_eq!((out, got), (vec![Say::Note { text: "40%".into() }, done], Some(ask)));
    }

    /// Something that isn't gachamod-cli, or one of another version: told so, and nothing reaches the page.
    #[test]
    fn a_caller_that_is_refused_hears_why() {
        let other = format!("{{\"v\":{},\"verb\":\"mods off\",\"args\":[\"Ellen\"]}}\n", protocol::VERSION + 1);
        for (sent, says) in [(other.as_str(), "another version"), ("GET / HTTP/1.1\n", "couldn't read that"), ("{}\n", "couldn't read that"), ("[1]\n", "couldn't read that")] {
            let (out, got) = heard(sent, vec![]);
            assert!(got.is_none(), "{sent}");
            assert!(matches!(&out[..], [Say::Failed { why, text, .. }] if why == "protocol" && text.contains(says)), "{sent}: {out:?}");
        }
    }

    /// Ctrl+C: whoever asked is gone, so the end of it comes back and gachamod tells the page.
    #[test]
    fn a_caller_that_leaves_ends_it() {
        tauri::async_runtime::block_on(async {
            let (mut here, there) = tokio::io::duplex(1024);
            here.write_all(format!("{}\n", serde_json::json!({ "v": protocol::VERSION, "verb": "status" })).as_bytes()).await.unwrap();
            let mut kept = None;
            let served = converse(there, |_, tell| { kept = Some(tell); 3 });
            let left = async { tokio::time::sleep(Duration::from_millis(50)).await; drop(here); };
            let (id, ()) = tokio::time::timeout(Duration::from_secs(5), async { tokio::join!(served, left) }).await.expect("it waits for nobody");
            assert_eq!(id, Some(3));
        });
    }

    /// The real pipe, made the way `listen` makes it, and a program of this user without administrator rights at the
    /// other end: in while gachamod runs as the user does, refused by Windows while it runs as administrator.
    #[cfg(windows)]
    #[test]
    fn who_may_connect() {
        let name = |what: &str| format!(r"\\.\pipe\gachamod-cli-apptest-{what}-{}", std::process::id());
        let open = |at: &str, write: bool| std::fs::OpenOptions::new().read(true).write(write).open(at).map(drop).map_err(|e| e.raw_os_error());
        let _in_runtime = tauri::async_runtime::handle().inner().enter();

        let at = name("user");
        let _one = door(&at, true, false).unwrap();
        // nobody takes the name while gachamod has it, and the next caller gets an end of their own
        assert!(door(&at, true, false).is_err());
        let _two = door(&at, false, false).unwrap();
        assert_eq!((open(&at, true), open(&at, true)), (Ok(()), Ok(())));

        if gacha_core::devtools::self_elevated() { return eprintln!("these tests run as administrator, skipping the refusal"); }
        let at = name("admin");
        let _door = door(&at, true, true).unwrap();
        const ACCESS_DENIED: i32 = 5;
        assert_eq!((open(&at, true), open(&at, false)), (Err(Some(ACCESS_DENIED)), Err(Some(ACCESS_DENIED))));
        // the caller can't make an end of the pipe of its own either, to stand in for gachamod
        assert_eq!(door(&at, false, true).unwrap_err().raw_os_error(), Some(ACCESS_DENIED));
    }

    /// It says what it's for and finds the programs in gachamod's folder by name.
    #[cfg(windows)]
    #[test]
    fn the_terminal_knows_gachamods_folder() {
        use std::io::Write;
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let dir = tempfile::Builder::new().prefix("a folder, with (signs) & more ").tempdir().unwrap();
        std::fs::write(dir.path().join("gm-probe.cmd"), "@echo it was found\r\n").unwrap();
        let mut c = terminal(dir.path()).creation_flags(CREATE_NO_WINDOW).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().unwrap();
        c.stdin.take().unwrap().write_all(b"gm-probe\r\nexit\r\n").unwrap();
        let said = c.wait_with_output().unwrap();
        let said = String::from_utf8_lossy(&said.stdout);
        assert!(said.contains("gachamod-cli works in this window. Start your chatbot here, or type gachamod-cli help.\r\n") && said.contains("it was found"), "{said}");
    }

    #[test]
    fn the_command_list_has_what_call_needs() {
        let all: serde_json::Value = serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/commands.json"))).unwrap();
        let find = |name: &str| all.as_array().unwrap().iter().find(|c| c["name"] == name).unwrap_or_else(|| panic!("{name} isn't there")).clone();
        assert_eq!(find("library_list")["args"], serde_json::json!([{ "name": "game", "type": "text" }]));
        let on = find("mods_set_enabled");
        assert_eq!(on["args"][1], serde_json::json!({ "name": "ids", "type": "list of text" }));
        assert_eq!(on["args"][3], serde_json::json!({ "name": "turnOffOthers", "type": "true or false, or left out" }));
        assert!(on["about"].as_str().unwrap().starts_with("`turn_off_others`"));
        assert!(all.as_array().unwrap().len() > 250);
    }
}
