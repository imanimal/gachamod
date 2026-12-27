//! gachamod's own log and crash files, in "<data folder>/logs". Owner: SYSTEM area.
//!
//! gachamod.log is plain text, one line per thing that happened, newest last. Past about 1 MB it becomes
//! gachamod.old.log and a new one starts. The same line again within a minute is counted, not written. A panic writes crash-<time>.json next to it, and a run that ended without
//! quitting (the process was killed, or crashed past what a panic hook sees) is noted at the next start. Telemetry
//! sends crash files when crash reports are on (telemetry.rs). Text that leaves the computer goes through `scrub`.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

static DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
static WRITING: Mutex<()> = Mutex::new(());
/// Hears every line as it's written (the app sends it to the window's console). Set once at startup.
static SINK: OnceLock<Box<dyn Fn(Level, &str) + Send + Sync>> = OnceLock::new();
const LOG: &str = "gachamod.log";
const OLD: &str = "gachamod.old.log";
const MAX: u64 = 1_000_000;
/// Present while gachamod runs; still there at a start means the last run didn't quit.
const RUNNING: &str = "running";

/// Where the log goes. Call once at startup, before anything is written.
pub fn init(data_dir: &Path) -> PathBuf {
    let dir = data_dir.join("logs");
    let _ = std::fs::create_dir_all(&dir);
    *DIR.lock().unwrap_or_else(|e| e.into_inner()) = Some(dir.clone());
    dir
}

pub fn dir() -> Option<PathBuf> { DIR.lock().ok()?.clone() }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level { Info, Warn, Error }

impl Level {
    fn tag(self) -> &'static str { match self { Level::Info => "info ", Level::Warn => "warn ", Level::Error => "error" } }
    pub fn name(self) -> &'static str { self.tag().trim_end() }
    pub fn parse(s: &str) -> Level { match s { "error" => Level::Error, "warn" => Level::Warn, _ => Level::Info } }
}

/// Pass every line written from now on to `f` too (once; later calls are ignored).
pub fn set_sink(f: impl Fn(Level, &str) + Send + Sync + 'static) { let _ = SINK.set(Box::new(f)); }

/// Add to the log. Lines after the first are indented, so one entry stays one block.
pub fn write(level: Level, text: &str) {
    write_file(level, text);
    if let Some(f) = SINK.get() { f(level, text); }
}

/// Add lines that came from the window: its console already shows them, so the sink doesn't hear them.
pub fn write_from_window(level: Level, text: &str) { write_file(level, text) }

fn write_file(level: Level, text: &str) {
    let Some(dir) = dir() else { return };
    let _one = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    let mut out = String::new();
    let before = LAST.lock().map(|mut l| next_line(&mut l, level, text)).unwrap_or(Some(None));
    match before {
        None => return,
        Some(Some((was, n))) => out.push_str(&format!("{now} {} (the line above came {n} more times)\r\n", was.tag())),
        Some(None) => {}
    }
    for (i, line) in text.trim_end().lines().enumerate() {
        out.push_str(&format!("{now} {} {}{line}\r\n", level.tag(), if i > 0 { "    " } else { "" }));
    }
    append_capped(&dir.join(LOG), &dir.join(OLD), MAX, out.as_bytes());
}

/// The line written last, so the same line again within a minute is counted instead of written (something that
/// fails on every check would fill the log with it).
struct Last { level: Level, text: String, at: std::time::Instant, repeats: u32 }
static LAST: Mutex<Option<Last>> = Mutex::new(None);
const AGAIN_AFTER: std::time::Duration = std::time::Duration::from_secs(60);

/// None when `text` repeats the last line within a minute: it's counted, not written. Otherwise it becomes the last
/// line, with the level and count of the line before it when that one came again unwritten.
fn next_line(last: &mut Option<Last>, level: Level, text: &str) -> Option<Option<(Level, u32)>> {
    if let Some(l) = last.as_mut().filter(|l| l.level == level && l.text == text && l.at.elapsed() < AGAIN_AFTER) {
        l.repeats += 1;
        return None;
    }
    let before = last.as_ref().filter(|l| l.repeats > 0).map(|l| (l.level, l.repeats));
    *last = Some(Last { level, text: text.to_string(), at: std::time::Instant::now(), repeats: 0 });
    Some(before)
}

/// Add `bytes` to the log `file`. Past `max` bytes it becomes `old` and a new one starts. When it can't be moved
/// (another program has it open), writing stops at twice `max`, so the log never grows without end.
pub(crate) fn append_capped(file: &Path, old: &Path, max: u64, bytes: &[u8]) {
    let len = file.metadata().map_or(0, |m| m.len());
    if len > max && std::fs::rename(file, old).is_err() && len > 2 * max { return; }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) { let _ = f.write_all(bytes); }
}

pub fn info(text: impl AsRef<str>) { write(Level::Info, text.as_ref()) }
pub fn warn(text: impl AsRef<str>) { write(Level::Warn, text.as_ref()) }
pub fn error(text: impl AsRef<str>) { write(Level::Error, text.as_ref()) }

/// The end of the log, at most `max` bytes (from the older file too when the new one is short), cut at a line.
pub fn tail(max: usize) -> String {
    let Some(dir) = dir() else { return String::new() };
    let _one = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let read = |n: &str| std::fs::read(dir.join(n)).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let mut text = read(LOG);
    if text.len() < max { text = read(OLD) + &text; }
    if text.len() <= max { return text; }
    let mut start = text.len() - max;
    while !text.is_char_boundary(start) { start += 1; }
    let cut = &text[start..];
    cut.find('\n').map_or(cut, |i| &cut[i + 1..]).to_string()
}

/// Take the user's own folder and account name, and the key of their Remote Install pairing, out of text that leaves the
/// computer.
pub fn scrub(text: &str) -> String {
    let home = std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default();
    let user = std::env::var(if cfg!(windows) { "USERNAME" } else { "USER" }).unwrap_or_default();
    scrub_with(text, &home, &user)
}

fn scrub_with(text: &str, home: &str, user: &str) -> String {
    let mut out = text.to_string();
    if home.len() > 3 {
        for h in [home.to_string(), home.replace('\\', "/"), home.replace('\\', "\\\\")] { out = replace_ci(&out, &h, "%USERPROFILE%"); }
    }
    if user.chars().count() >= 3 { out = replace_ci(&out, user, "<user>"); }
    without_pairing(&out)
}

/// Blank the member id and key in a GameBanana pairing link (`gachamod://rdl/<member>/<key>`, gb_account.rs) and in the
/// address its queue is read from (`RemoteInstall/<member>/<key>/...`), percent-encoded or cut short too.
fn without_pairing(text: &str) -> String {
    let low = text.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let (mut done, mut from) = (0, 0);
    while let Some(word) = ["rdl", "remoteinstall"].iter().filter_map(|w| low[from..].find(w).map(|i| from + i + w.len())).min() {
        from = word;
        let Some(rest) = past_slash(&low[word..]).filter(|r| r.starts_with(|c: char| c.is_ascii_digit() || c == '%')) else { continue };
        out.push_str(&text[done..word]);
        out.push_str("/<hidden>");
        done = low.len() - rest.len() + rest.find(|c: char| c.is_whitespace() || "\"'`<>()[]{},;".contains(c)).unwrap_or(rest.len());
        from = done;
    }
    out.push_str(&text[done..]);
    out
}

/// `s` (in small letters) after the slashes it starts with: plain, escaped in JSON (`\/`) or percent-encoded any number of
/// times. None when it starts with none.
fn past_slash(s: &str) -> Option<&str> {
    let mut rest = s;
    loop {
        let plain = rest.trim_start_matches(['/', '\\']);
        let next = plain.strip_prefix('%').and_then(|p| p.trim_start_matches("25").strip_prefix("2f")).unwrap_or(plain);
        if next.len() == rest.len() { break; }
        rest = next;
    }
    (rest.len() < s.len()).then_some(rest)
}

/// Replace every match of `from`, ignoring ASCII case.
fn replace_ci(text: &str, from: &str, to: &str) -> String {
    if from.is_empty() { return text.to_string(); }
    let (low, find) = (text.to_ascii_lowercase(), from.to_ascii_lowercase());
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(i) = low[at..].find(&find) {
        out.push_str(&text[at..at + i]);
        out.push_str(to);
        at += i + find.len();
    }
    out.push_str(&text[at..]);
    out
}

// ── crashes ──

/// What a crash file holds.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default)]
pub struct Crash {
    /// "panic" (Rust), "ui" (the window's code), "exit" (the run ended without quitting) or "render" (a rendering
    /// problem, render_log::report).
    pub kind: String,
    pub message: String,
    /// The source line, for a panic.
    #[serde(default)]
    pub at: String,
    #[serde(default)]
    pub stack: String,
    pub version: String,
    /// RFC 3339.
    pub time: String,
}

/// Keep a crash for telemetry to send (`pending`), and as a report in `<data>/reports` (reports.rs). The window's own
/// errors write their report with what the window knows (commands/report.rs `report_ui_error`), so not here.
pub fn save_crash(c: &Crash) {
    let Some(dir) = dir() else { return };
    let name = format!("crash-{}.json", chrono::Utc::now().timestamp_millis());
    if let Ok(text) = serde_json::to_string_pretty(c) { let _ = std::fs::write(dir.join(name), text); }
    prune(&dir);
    if c.kind != "ui" { crate::reports::from_crash(c); }
}

/// Crash files not sent yet, oldest first.
pub fn pending() -> Vec<(PathBuf, Crash)> {
    let Some(dir) = dir() else { return Vec::new() };
    let mut v: Vec<(PathBuf, Crash)> = std::fs::read_dir(&dir).into_iter().flatten().flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("crash-") && n.ends_with(".json") && !n.ends_with(".sent.json")))
        .filter_map(|p| { let c = serde_json::from_slice::<Crash>(&std::fs::read(&p).ok()?).ok()?; Some((p, c)) })
        .collect();
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}

/// A crash went out: keep the file as sent (the newest 20 stay for the player to look at).
pub fn mark_sent(path: &Path) {
    let sent = path.with_extension("sent.json");
    let _ = std::fs::rename(path, sent);
}

fn prune(dir: &Path) {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("crash-"))).collect();
    if v.len() <= 20 { return; }
    v.sort();
    for p in &v[..v.len() - 20] { let _ = std::fs::remove_file(p); }
}

/// Write a crash file and a log line for every panic, then let the usual handling go on.
pub fn catch_panics(version: &'static str) {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let message = info.payload().downcast_ref::<&str>().map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_else(|| "a panic".into());
        let at = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let thread = std::thread::current().name().unwrap_or("a thread").to_string();
        let stack = std::backtrace::Backtrace::force_capture().to_string();
        error(format!("crash in {thread} at {at}: {message}"));
        save_crash(&Crash { kind: "panic".into(), message: format!("{message} (in {thread})"), at, stack, version: version.into(), time: chrono::Utc::now().to_rfc3339() });
        before(info);
    }));
}

/// gachamod started: when the last run ended without quitting and left no crash file, note it as a crash with the
/// end of its log. Debug builds skip this, since `tauri dev` stops the app on every rebuild.
pub fn started(version: &str) {
    let Some(dir) = dir() else { return };
    let marker = dir.join(RUNNING);
    if marker.exists() && !cfg!(debug_assertions) {
        let since = marker.metadata().and_then(|m| m.modified()).ok();
        let crashed = std::fs::read_dir(&dir).into_iter().flatten().flatten().any(|e| {
            e.file_name().to_string_lossy().starts_with("crash-") && e.metadata().and_then(|m| m.modified()).ok().zip(since).is_some_and(|(t, s)| t >= s)
        });
        if !crashed {
            save_crash(&Crash { kind: "exit".into(), message: "gachamod closed without quitting".into(), at: String::new(), stack: lifecycle(&tail(6000)), version: version.into(), time: chrono::Utc::now().to_rfc3339() });
        }
    }
    let _ = std::fs::write(&marker, b"");
    info(format!("gachamod {version} started{}", if crate::devtools::self_elevated() { " as administrator" } else { "" }));
}

/// What an "exit" report may send from the end of the log, which goes out without the player asking: the app's own
/// start, quit, crash and sending lines in full, and only the time and level of every other line, since those name
/// mods, folders and accounts.
fn lifecycle(log: &str) -> String {
    const KEEP: [&str; 5] = ["gachamod ", "crash in ", "sent ", "usage counts weren't sent", "crash reports weren't sent"];
    log.lines()
        .filter_map(|l| match (l.get(..25), l.get(26..)) {
            (Some(head), Some(text)) if KEEP.iter().any(|k| text.starts_with(k)) => Some(format!("{head} {}", text.trim_end())),
            (Some(head), _) => Some(head.trim_end().to_string()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// gachamod is quitting normally.
pub fn quitting() {
    info("gachamod quit");
    if let Some(dir) = dir() { let _ = std::fs::remove_file(dir.join(RUNNING)); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrub_takes_out_the_home_folder_and_name() {
        let t = "C:\\Users\\Alex\\AppData\\x.ini and c:\\users\\alex\\y, C:/Users/Alex/z, C:\\\\Users\\\\Alex\\\\w, by alex";
        let s = scrub_with(t, "C:\\Users\\Alex", "Alex");
        assert!(!s.to_ascii_lowercase().contains("alex"), "{s}");
        assert!(s.starts_with("%USERPROFILE%\\AppData\\x.ini"));
        // a short name isn't taken out of every word
        assert_eq!(scrub_with("an ok text", "", "ok"), "an ok text");
    }

    #[test]
    fn scrub_takes_out_the_pairing_key() {
        for link in ["gachamod://rdl/1234567/s3cret_K-y", "GACHAMOD://RDL/1234567/s3cret_K-y/", "gachamod:rdl/1234567/s3cret_K-y?x=1", "gachamod:rdl%2F1234567%2Fs3cret_K-y",
            "gachamod%3A%2F%2Frdl%2f1234567%2fs3cret_K-y", "gachamod%253A%252F%252Frdl%252F1234567%252Fs3cret_K-y", "gachamod:\\/\\/rdl\\/1234567\\/s3cret_K-y",
            "gachamod://rdl//1234567//s3cret_K-y", "gachamod://rdl/%31234567/s3cret_K-y", "https://gamebanana.com/apiv11/RemoteInstall/1234567/s3cret_K-y/Gachamod"] {
            for text in [format!("call x {{\"url\":\"{link}\"}} ok 3ms"), format!("couldn't open {link}"), format!("({link}) twice {link}, done")] {
                let s = scrub_with(&text, "", "");
                assert!(!s.contains("234567") && !s.contains("s3cret") && !s.contains("K-y"), "{s}");
                assert_eq!(scrub_with(&s, "", ""), s, "scrubbed again");
            }
        }
        assert_eq!(scrub_with("call x {\"url\":\"gachamod://rdl/1234567/s3c…\"} ok 3ms", "", ""), "call x {\"url\":\"gachamod://rdl/<hidden>\"} ok 3ms");
        for plain in ["it hardly shows", "D:\\Mods\\Birdland\\1.ini", "RemoteInstall/Enroll/Gachamod", "rdl", "rdl/", "100% rdl/é"] { assert_eq!(scrub_with(plain, "", ""), plain); }
    }

    #[test]
    fn the_same_line_again_is_counted_not_written() {
        let mut last = None;
        assert_eq!(next_line(&mut last, Level::Warn, "couldn't reach GitHub"), Some(None));
        for _ in 0..500 { assert_eq!(next_line(&mut last, Level::Warn, "couldn't reach GitHub"), None); }
        // another level or text is written, and says how often the one before came
        assert_eq!(next_line(&mut last, Level::Info, "couldn't reach GitHub"), Some(Some((Level::Warn, 500))));
        assert_eq!(next_line(&mut last, Level::Info, "done"), Some(None));
        // after a minute the same line is written again
        last.as_mut().unwrap().at -= AGAIN_AFTER;
        assert_eq!(next_line(&mut last, Level::Info, "done"), Some(None));
    }

    #[test]
    fn a_log_never_grows_without_end() {
        let d = tempfile::tempdir().unwrap();
        let (file, old) = (d.path().join("a.log"), d.path().join("a.old.log"));
        for _ in 0..100 { append_capped(&file, &old, 1000, &[b'x'; 100]); }
        assert!(file.metadata().unwrap().len() <= 1100);
        assert!(old.metadata().unwrap().len() <= 1100);
        // a log that can't be moved aside (here: something in the way that a file can't replace) stops at twice the size
        let stuck = d.path().join("b.log");
        let blocker = d.path().join("b.old.log");
        std::fs::create_dir_all(blocker.join("in-the-way")).unwrap();
        for _ in 0..100 { append_capped(&stuck, &blocker, 1000, &[b'x'; 100]); }
        assert!(stuck.metadata().unwrap().len() <= 2100, "{}", stuck.metadata().unwrap().len());
    }

    #[test]
    fn exit_reports_keep_only_the_apps_own_lines() {
        let log = "2026-12-05 10:00:00 info  gachamod 0.2.0 started\r\n\
2026-12-05 10:00:01 info  Ran fixer on Ellen Bikini\r\n\
2026-12-05 10:00:02 error Couldn't move D:\\Games\\Mods\\Ellen\r\n\
2026-12-05 10:00:03 info  Signed in to GameBanana as member 123\r\n\
2026-12-05 10:00:04 warn  crash reports weren't sent: offline\r\n";
        let out = lifecycle(log);
        assert!(out.contains("gachamod 0.2.0 started") && out.contains("crash reports weren't sent: offline"), "{out}");
        assert!(out.contains("2026-12-05 10:00:02 error"), "{out}");
        for gone in ["Ellen", "Games", "member", "fixer"] { assert!(!out.contains(gone), "{out}"); }
    }

    #[test]
    fn replace_ignores_case_and_keeps_the_rest() {
        assert_eq!(replace_ci("aXbxc", "x", "-"), "a-b-c");
        assert_eq!(replace_ci("héllo HELLO", "hello", "hi"), "héllo hi");
    }
}
