//! Download a file to a folder, hashing it on the way (MD5, as GameBanana lists file hashes). Written to
//! `<name>.part` and renamed when complete, so a broken download never looks finished.

use crate::error::{Error, Result};
use futures_util::StreamExt;
use md5::{Digest, Md5};
use reqwest::Url;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;

pub const CANCELLED: &str = "Cancelled. Retry resumes it";
/// The finished file isn't the one the site lists (its MD5 differs).
pub const DAMAGED: &str = "The download came out damaged. Press Retry to download it again";

/// How often a download checks that the drive still has room, in bytes written.
const ROOM_EVERY: u64 = 64 << 20;
/// A download that got this much further since its first failed try gets its tries back.
const GOT_ON: u64 = 1 << 20;

pub struct Downloaded { pub path: PathBuf, pub size: u64, pub md5: String }

/// GameBanana's file servers that serve `/mods/<file>` (`filecache<N>.gamebanana.com`, see docs/research.md).
/// `/dl/<fileId>` always sends a file to the same one, and any of them can drop to a few hundred KB/s for a while
/// when the others serve the same file at full speed.
const GB_FILE_SERVERS: &[u8] = &[20, 31, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 52, 53, 54];

/// When a download counts as slow, and where else it can get the same file.
pub struct Switch {
    /// Bytes per second. Slower than this for a whole `window` moves the download.
    pub below: u64,
    pub window: Duration,
    /// Less than this left to fetch is not worth a new connection.
    pub min_left: u64,
    /// The most moves for one download.
    pub most: u32,
    /// The same file on other servers, given the address the download ended up at (after redirects).
    pub others: fn(&Url) -> Vec<Url>,
}

/// Under 1 MB/s for 8 seconds with 8 MB or more to go: carry on from another of GameBanana's file servers.
pub static GAMEBANANA: Switch = Switch { below: 1_000_000, window: Duration::from_secs(8), min_left: 8_000_000, most: 3, others: gb_other_servers };

/// The same file on GameBanana's other file servers. Empty for any other address.
pub fn gb_other_servers(at: &Url) -> Vec<Url> {
    let Some(n) = at.host_str().and_then(|h| h.strip_prefix("filecache")?.strip_suffix(".gamebanana.com")?.parse::<u8>().ok()) else {
        return Vec::new();
    };
    if !at.path().starts_with("/mods/") { return Vec::new(); }
    GB_FILE_SERVERS.iter().filter(|&&o| o != n).filter_map(|o| {
        let mut u = at.clone();
        u.set_host(Some(&format!("filecache{o}.gamebanana.com"))).ok()?;
        Some(u)
    }).collect()
}

/// The site a link is on, as people know it: the known ones by name (their file servers too), else the host.
pub fn site_of(url: &str) -> String {
    let host = Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_ascii_lowercase)).unwrap_or_default();
    let on = |d: &str| host == d || host.ends_with(&format!(".{d}"));
    if on("gamebanana.com") { "GameBanana".into() }
    else if on("github.com") || on("githubusercontent.com") { "GitHub".into() }
    else if on("gitlab.com") { "GitLab".into() }
    else if on("codeberg.org") { "Codeberg".into() }
    else if on("huggingface.co") || on("hf.co") { "Hugging Face".into() }
    else if on("dropbox.com") { "Dropbox".into() }
    else if on("drive.google.com") { "Google Drive".into() }
    else if host.is_empty() { "The server".into() }
    else { host.trim_start_matches("www.").to_string() }
}

/// A file name safe on Windows: no path characters, not a device name like `con.zip`, and short enough to fit.
pub fn safe_file_name(name: &str) -> String {
    let s: String = name.chars().map(|c| if "<>:\"/\\|?*".contains(c) || c.is_control() { '_' } else { c }).collect();
    let mut s = s.trim().trim_end_matches(['.', ' ']).to_string();
    // long names lose the middle, so the extension stays
    if s.chars().count() > 150 {
        let ext: String = Path::new(&s).extension().map(|e| e.to_string_lossy().chars().take(16).collect()).unwrap_or_default();
        let stem: String = s.chars().take(150 - ext.len().min(16) - 1).collect();
        s = if ext.is_empty() { stem } else { format!("{}.{ext}", stem.trim_end_matches(['.', ' '])) };
    }
    // Linux counts bytes: the middle goes there too, and the extension stays
    if crate::platform::fit_name(&s).len() < s.len() {
        let ext: String = Path::new(&s).extension().map(|e| e.to_string_lossy().chars().take(16).collect()).unwrap_or_default();
        let stem = crate::platform::fit_name(&s);
        let stem = &stem[..stem.len().saturating_sub(ext.len() + 1)];
        let stem = { let mut end = stem.len(); while !stem.is_char_boundary(end) { end -= 1; } &stem[..end] };
        s = if ext.is_empty() { stem.to_string() } else { format!("{}.{ext}", stem.trim_end_matches(['.', ' '])) };
    }
    let stem = s.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let port = stem.strip_prefix("COM").or_else(|| stem.strip_prefix("LPT")).is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit() || matches!(n, "¹" | "²" | "³"));
    if port || matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") { s.insert(0, '_'); }
    if s.is_empty() { "download.bin".into() } else { s }
}

/// Where an unfinished download of `file_name` in `dir` is kept (`<name>.part`).
pub fn part_path(dir: &Path, file_name: &str) -> PathBuf {
    let path = dir.join(safe_file_name(file_name));
    path.with_extension(format!("{}part", path.extension().map(|e| format!("{}.", e.to_string_lossy())).unwrap_or_default()))
}

/// `progress(received, total)` is called as bytes arrive. A connection that drops is picked up again where it
/// stopped (a Range request), up to five times in a row with a growing pause, so a long download survives
/// a hiccup. With `switch`, a download that stays slow carries on from another server with the same file, and goes
/// back to `url` if that server fails.
pub async fn download(http: &reqwest::Client, url: &str, dir: &Path, file_name: &str, switch: Option<&Switch>,
                      progress: impl FnMut(u64, Option<u64>) -> bool) -> Result<Downloaded> {
    download_noting(http, url, dir, file_name, switch, None, progress, |_| {}).await
}

/// `download`, telling `note` what it is doing when that isn't receiving bytes: connecting, waiting to try again
/// after the connection dropped, moving to another server, checking the finished file. An empty note means bytes are
/// arriving and there is nothing more to say. With `md5`, a finished file with another hash is deleted and never
/// becomes the real file.
#[allow(clippy::too_many_arguments)]
pub async fn download_noting(http: &reqwest::Client, url: &str, dir: &Path, file_name: &str, switch: Option<&Switch>, md5: Option<&str>,
                             mut progress: impl FnMut(u64, Option<u64>) -> bool, mut note: impl FnMut(String)) -> Result<Downloaded> {
    tokio::fs::create_dir_all(dir).await?;
    let path = dir.join(safe_file_name(file_name));
    let part = part_path(dir, file_name);
    let mut attempt = 0u32;
    // how far it was when the tries were counted from none
    let mut reached = tokio::fs::metadata(&part).await.map(|m| m.len()).unwrap_or(0);
    // the server the download moved to, the ones it left (slow or failed), and the full size `url` gave
    let mut other: Option<Url> = None;
    let mut left: HashSet<String> = HashSet::new();
    let mut moves = 0u32;
    let mut size: Option<u64> = None;
    // said once bytes flow again after a move, so the row keeps saying why the server changed
    let mut moved = String::new();
    let site = site_of(url);
    loop {
        let watch = switch.filter(|s| moves < s.most);
        let from = other.as_ref().map_or(url, |u| u.as_str());
        let host = Url::parse(from).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_else(|| "the server".into());
        note(format!("Connecting to {host}"));
        let step = try_download(http, from, &part, other.is_some(), size, watch, (&site, file_name), &mut progress, &mut || note(moved.clone())).await;
        match step {
            Ok(Step::Done) => break,
            // the saved part was from another copy of the file and is deleted: start over right away
            Ok(Step::Again) => {}
            Ok(Step::Slow { at, total, rate }) => {
                size = size.or(total);
                left.insert(origin(&at));
                let s = watch.expect("only a watched download is slow");
                moves += 1;
                match pick((s.others)(&at).into_iter().filter(|u| !left.contains(&origin(u))).collect()) {
                    Some(next) => {
                        crate::logs::info(format!("Download of {file_name}: {} gave {} KB/s, carrying on from {}",
                            at.host_str().unwrap_or("?"), rate / 1000, next.host_str().unwrap_or("?")));
                        moved = format!("Moved to another GameBanana server, the last one sent {} KB/s", rate / 1000);
                        other = Some(next);
                    }
                    // nowhere left to go: stay, and stop watching
                    None => moves = s.most,
                }
            }
            Err(e) if matches!(&e, Error::Invalid(m) if m == CANCELLED) => return Err(e),
            Err(e) => match other.take() {
                Some(failed) => {
                    crate::logs::info(format!("Download of {file_name}: {} failed ({e}), back to {url}", failed.host_str().unwrap_or("?")));
                    left.insert(origin(&failed));
                    moved = "Back on the first server, the other one stopped".into();
                }
                None if worth_again(&e) => {
                    let have = tokio::fs::metadata(&part).await.map(|m| m.len()).unwrap_or(0);
                    // a line that drops now and then still gets a large file: the tries count only while nothing comes
                    if have >= reached + GOT_ON { reached = have; attempt = 0; }
                    if attempt >= 5 { return Err(e); }
                    attempt += 1;
                    // a cancel is otherwise only seen when bytes arrive: ask before and after the pause, so a dead
                    // connection doesn't keep the download's place for minutes
                    if !progress(have, size) { return Err(Error::Invalid(CANCELLED.into())); }
                    let secs = pause_secs(attempt);
                    note(match &e {
                        Error::Unreachable { site, .. } => format!("{site} didn't answer. Trying again in {secs} s (try {attempt} of 5)"),
                        Error::Site { site, status, .. } => format!("{site} answered {status}. Trying again in {secs} s (try {attempt} of 5)"),
                        _ => format!("The connection dropped. Trying again in {secs} s (try {attempt} of 5)"),
                    });
                    pause(attempt).await;
                    if !progress(have, size) { return Err(Error::Invalid(CANCELLED.into())); }
                }
                None => return Err(e),
            },
        }
    }
    // hash the finished file in one pass (it may have arrived in pieces)
    note("Checking the downloaded file".into());
    let (size, got) = hash_file(&part).await?;
    if md5.is_some_and(|w| !w.trim().eq_ignore_ascii_case(&got)) {
        let _ = tokio::fs::remove_file(&part).await;
        return Err(Error::Invalid(DAMAGED.into()));
    }
    let path = finish(&part, &path).await?;
    Ok(Downloaded { path, size, md5: got })
}

/// Rename the finished `.part` to `path`, or to `name (2).ext` and so on when a file is there: never over one.
async fn finish(part: &Path, path: &Path) -> Result<PathBuf> {
    let (part, path) = (part.to_path_buf(), path.to_path_buf());
    tokio::task::spawn_blocking(move || {
        let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
        for n in 1..100 {
            let to = if n == 1 { path.clone() } else { path.with_file_name(format!("{stem} ({n}){ext}")) };
            match crate::platform::rename_new(&part, &to) {
                Ok(()) => return Ok(to),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e.into()),
            }
        }
        Err(Error::Conflict("Couldn't name the downloaded file. Clear some old downloads, then try again".into()))
    }).await.map_err(|e| Error::Invalid(e.to_string()))?
}

/// A failed try worth repeating by itself after a pause: no answer, a dropped connection, or a busy server. A site
/// limiting this PC (429) isn't asked again so soon.
fn worth_again(e: &Error) -> bool {
    matches!(e, Error::Network(_) | Error::Unreachable { .. } | Error::Site { status: 408 | 500..=599, .. })
}

/// A download that ended because nothing came back: the site can't be reached, or the connection keeps dropping.
pub fn no_answer(e: &Error) -> bool { matches!(e, Error::Network(_) | Error::Unreachable { .. }) }

/// Whether the site of `url` answers at all, whatever it says.
pub async fn answers(http: &reqwest::Client, url: &str) -> bool {
    let Ok(mut at) = Url::parse(url) else { return true };
    at.set_path("/");
    at.set_query(None);
    match http.head(at).timeout(Duration::from_secs(10)).send().await { Ok(_) => true, Err(e) => e.is_redirect() }
}

fn mb(bytes: u64) -> String { format!("{:.1}", bytes as f64 / 1_048_576.0) }

fn pause_secs(attempt: u32) -> u64 { 2u64.pow(attempt.min(4)) }
async fn pause(attempt: u32) { tokio::time::sleep(Duration::from_millis(pause_secs(attempt) * SECOND.load(Ordering::Relaxed))).await; }
/// What a second of those pauses lasts, in milliseconds. Tests make it short.
#[doc(hidden)]
pub static SECOND: AtomicU64 = AtomicU64::new(1000);

fn origin(u: &Url) -> String { u.origin().ascii_serialization() }

/// One of `v` at random, so downloads that move spread over the servers.
fn pick<T>(mut v: Vec<T>) -> Option<T> {
    if v.is_empty() { return None; }
    let mut b = [0u8; 8];
    let _ = getrandom::fill(&mut b);
    Some(v.swap_remove((u64::from_le_bytes(b) % v.len() as u64) as usize))
}

async fn hash_file(p: &Path) -> Result<(u64, String)> {
    let mut f = tokio::fs::File::open(p).await?;
    let mut hash = Md5::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut n_all = 0u64;
    loop {
        let n = tokio::io::AsyncReadExt::read(&mut f, &mut buf).await?;
        if n == 0 { break; }
        hash.update(&buf[..n]);
        n_all += n as u64;
    }
    Ok((n_all, hex::encode(hash.finalize())))
}

enum Step {
    Done,
    /// The saved part didn't match the file and is deleted, so the next try starts from the beginning.
    Again,
    /// Slower than the switch allows. `at` is where the bytes came from, `total` the full size it gave.
    Slow { at: Url, total: Option<u64>, rate: u64 },
}

/// One request: from the start, or the rest of a `.part` left by an earlier try. `strict` is for a server other than
/// the file's own link: it fails instead of starting over or sending a file of another `size`. `(site, name)` name the
/// site the link is on and the file, for the errors.
#[allow(clippy::too_many_arguments)]
async fn try_download(http: &reqwest::Client, url: &str, part: &Path, strict: bool, size: Option<u64>, watch: Option<&Switch>,
                      (site, name): (&str, &str), progress: &mut impl FnMut(u64, Option<u64>) -> bool, flowing: &mut impl FnMut()) -> Result<Step> {
    let have = tokio::fs::metadata(part).await.map(|m| m.len()).unwrap_or(0);
    let mut req = http.get(url);
    if have > 0 { req = req.header("Range", format!("bytes={have}-")); }
    let resp = req.send().await.map_err(|e| Error::unreachable(site, e.without_url()))?;
    // asked for the rest of a file that is already complete: only when the part is the size the server has
    // ("Content-Range: bytes */<size>"), else the part is from another file or another copy
    if have > 0 && resp.status().as_u16() == 416 {
        let full = resp.headers().get(reqwest::header::CONTENT_RANGE).and_then(|v| v.to_str().ok())
            .and_then(|v| v.rsplit('/').next()?.trim().parse::<u64>().ok()).or(size);
        if full.is_none_or(|n| n == have) { progress(have, Some(have)); return Ok(Step::Done); }
        if strict { return Err(Error::Network("the copy is another size".into())); }
        let _ = tokio::fs::remove_file(part).await;
        return Ok(Step::Again);
    }
    // with the status the server sent, so a busy server (408, 5xx: tried again by itself) reads apart from a file that is gone
    let code = resp.status().as_u16();
    if code == 429 { return Err(Error::RateLimited { site: site.into(), wait: "a few minutes" }); }
    if !resp.status().is_success() {
        return Err(Error::Site { site: site.into(), status: code, message: format!("{name} didn't download") });
    }
    // a page about the file, a sign-in or a question, sent as if it were the file
    if resp.headers().get(reqwest::header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).is_some_and(|t| t.starts_with("text/html")) {
        return Err(Error::Site { site: site.into(), status: code, message: format!("{name} didn't download") });
    }
    let resumed = have > 0 && resp.status().as_u16() == 206;
    let mut received = if resumed { have } else { 0 };
    let total = resp.content_length().map(|l| l + received);
    if strict && have > 0 && !resumed { return Err(Error::Network("it can't resume".into())); }
    if strict && size.is_some() && total != size { return Err(Error::Network("the copy is another size".into())); }
    let at = resp.url().clone();
    let watch = watch.filter(|s| !(s.others)(&at).is_empty());
    let to_go = |received: u64| total.map_or(0, |t| t.saturating_sub(received));
    // room for the rest before a byte is written, and again every so often (a size the server didn't give)
    let dir = part.parent().unwrap_or(Path::new("."));
    crate::platform::ensure_room(dir, to_go(received))?;
    let mut file = if resumed { tokio::fs::OpenOptions::new().append(true).open(part).await? } else { tokio::fs::File::create(part).await? };
    let mut stream = resp.bytes_stream();
    flowing();
    let mut window = (Instant::now(), received);
    let mut checked = received;
    loop {
        let next = match watch {
            Some(s) => match tokio::time::timeout(s.window, stream.next()).await {
                Ok(n) => n,
                // nothing at all for a whole window
                Err(_) if to_go(received) >= s.min_left => { file.flush().await?; return Ok(Step::Slow { at, total, rate: 0 }); }
                Err(_) => stream.next().await,
            },
            None => stream.next().await,
        };
        let Some(chunk) = next else { break };
        let chunk = chunk.map_err(|e| {
            crate::logs::warn(format!("download from {site} dropped: {}", e.without_url()));
            Error::Network(format!("The connection to {site} keeps dropping. Press Retry, and the download goes on from where it stopped"))
        })?;
        file.write_all(&chunk).await?;
        received += chunk.len() as u64;
        if received - checked >= ROOM_EVERY {
            checked = received;
            // the part stays, so Retry resumes once there is room
            if let Err(e) = crate::platform::ensure_room(dir, to_go(received)) { file.flush().await?; return Err(e); }
        }
        // false: the user cancelled; the part stays, so starting it again resumes
        if !progress(received, total) { file.flush().await?; return Err(Error::Invalid(CANCELLED.into())); }
        if let Some(s) = watch {
            let took = window.0.elapsed();
            if took >= s.window {
                let rate = ((received - window.1) as f64 / took.as_secs_f64()) as u64;
                if rate < s.below && to_go(received) >= s.min_left {
                    file.flush().await?;
                    return Ok(Step::Slow { at, total, rate });
                }
                window = (Instant::now(), received);
            }
        }
    }
    file.flush().await?;
    drop(file);
    if total.is_some_and(|t| t != received) {
        // keep the part: the next try asks for the rest
        return Err(Error::Network(format!("The download stopped at {} of {} MB. Press Retry, and it goes on from there", mb(received), mb(total.unwrap_or(0)))));
    }
    Ok(Step::Done)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::sync::{Arc, Mutex, OnceLock};

    /// A one-file HTTP server that honours Range requests. It writes `piece` bytes at a time with `pause` between
    /// them, and records where each request started.
    fn serve_paced(body: &'static [u8], piece: usize, pause: Duration) -> (String, Arc<Mutex<Vec<usize>>>) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let starts = Arc::new(Mutex::new(Vec::new()));
        let seen = starts.clone();
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let seen = seen.clone();
                std::thread::spawn(move || {
                    let mut r = BufReader::new(s.try_clone().unwrap());
                    let mut from = 0usize;
                    loop {
                        let mut line = String::new();
                        if r.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" { break; }
                        if let Some(v) = line.to_lowercase().strip_prefix("range: bytes=") { from = v.trim().trim_end_matches('-').parse().unwrap_or(0); }
                    }
                    seen.lock().unwrap().push(from);
                    let mut s = s;
                    let part = &body[from.min(body.len())..];
                    let status = if from > 0 { "206 Partial Content" } else { "200 OK" };
                    let _ = write!(s, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", part.len());
                    for p in part.chunks(piece.max(1)) {
                        if s.write_all(p).is_err() { return; }
                        let _ = s.flush();
                        if !pause.is_zero() { std::thread::sleep(pause); }
                    }
                });
            }
        });
        (format!("http://{addr}/mods/file.zip"), starts)
    }

    fn serve(body: &'static [u8]) -> String { serve_paced(body, body.len(), Duration::ZERO).0 }

    fn bytes(n: usize) -> &'static [u8] { Box::leak((0..n).map(|i| (i % 251) as u8).collect::<Vec<_>>().into_boxed_slice()) }

    fn http() -> reqwest::Client { reqwest::Client::builder().no_proxy().build().unwrap() }

    #[tokio::test]
    async fn resumes_a_part_file_and_hashes_the_whole() {
        let body: &'static [u8] = b"hello world, this is a mod archive";
        let url = serve(body);
        let dir = tempfile::tempdir().unwrap();
        // half of it is already there from an earlier try
        std::fs::write(dir.path().join("m.zip.part"), &body[..10]).unwrap();
        let d = download(&http(), &url, dir.path(), "m.zip", None, |_, _| true).await.unwrap();
        assert_eq!(std::fs::read(&d.path).unwrap(), body);
        assert_eq!(d.md5, hex::encode(Md5::digest(body)));
        assert!(!dir.path().join("m.zip.part").exists());
    }

    static FAST: OnceLock<String> = OnceLock::new();
    static WRONG: OnceLock<String> = OnceLock::new();
    fn to_fast(_: &Url) -> Vec<Url> { vec![FAST.get().unwrap().parse().unwrap()] }
    fn to_wrong(_: &Url) -> Vec<Url> { vec![WRONG.get().unwrap().parse().unwrap()] }
    fn quick(others: fn(&Url) -> Vec<Url>) -> Switch {
        Switch { below: 1_000_000, window: Duration::from_millis(200), min_left: 10_000, most: 3, others }
    }

    #[tokio::test]
    async fn a_slow_server_hands_the_rest_to_a_fast_one() {
        let body = bytes(200_000);
        // about 100 KB/s
        let (slow, slow_starts) = serve_paced(body, 1000, Duration::from_millis(10));
        let (fast, fast_starts) = serve_paced(body, 64 * 1024, Duration::ZERO);
        FAST.set(fast).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let d = download(&http(), &slow, dir.path(), "m.zip", Some(&quick(to_fast)), |_, _| true).await.unwrap();
        assert_eq!(std::fs::read(&d.path).unwrap(), body);
        assert_eq!(*slow_starts.lock().unwrap(), vec![0]);
        let fast_starts = fast_starts.lock().unwrap();
        assert_eq!(fast_starts.len(), 1);
        assert!(fast_starts[0] > 0, "the fast server only sends the rest");
    }

    #[tokio::test]
    async fn another_server_with_a_different_file_is_left_alone() {
        let body = bytes(60_000);
        let (slow, slow_starts) = serve_paced(body, 1000, Duration::from_millis(10));
        let (wrong, wrong_starts) = serve_paced(bytes(90_000), 64 * 1024, Duration::ZERO);
        WRONG.set(wrong).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let d = download(&http(), &slow, dir.path(), "m.zip", Some(&quick(to_wrong)), |_, _| true).await.unwrap();
        assert_eq!(std::fs::read(&d.path).unwrap(), body);
        assert_eq!(wrong_starts.lock().unwrap().len(), 1);
        // back to its own link, which finished it
        assert!(slow_starts.lock().unwrap().len() >= 2);
    }

    /// A server that sends `piece` bytes of the file and then hangs up, every time.
    fn serve_dropping(body: &'static [u8], piece: usize) -> (String, Arc<Mutex<Vec<usize>>>) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let starts = Arc::new(Mutex::new(Vec::new()));
        let seen = starts.clone();
        std::thread::spawn(move || {
            for mut s in l.incoming().flatten() {
                let mut r = BufReader::new(s.try_clone().unwrap());
                let mut from = 0usize;
                loop {
                    let mut line = String::new();
                    if r.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" { break; }
                    if let Some(v) = line.to_lowercase().strip_prefix("range: bytes=") { from = v.trim().trim_end_matches('-').parse().unwrap_or(0); }
                }
                seen.lock().unwrap().push(from);
                let rest = &body[from.min(body.len())..];
                let _ = write!(s, "HTTP/1.1 {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", if from > 0 { "206 Partial Content" } else { "200 OK" }, rest.len());
                let _ = s.write_all(&rest[..rest.len().min(piece)]);
            }
        });
        (format!("http://{addr}/mods/file.zip"), starts)
    }

    #[tokio::test]
    async fn a_line_that_keeps_dropping_still_gets_a_large_file() {
        SECOND.store(5, Ordering::Relaxed);
        let body = bytes(12 << 20);
        let (url, starts) = serve_dropping(body, 3 << 19);
        let dir = tempfile::tempdir().unwrap();
        let d = download(&http(), &url, dir.path(), "m.zip", None, |_, _| true).await.unwrap();
        assert!(std::fs::read(&d.path).unwrap() == body);
        assert_eq!(starts.lock().unwrap().len(), 8, "more drops than tries, each a step further");
        // one that never gets anywhere ends after its tries, with the part kept
        let (url, starts) = serve_dropping(body, 1000);
        let e = download(&http(), &url, dir.path(), "n.zip", None, |_, _| true).await.err().unwrap();
        assert!(no_answer(&e), "{e}");
        assert_eq!((starts.lock().unwrap().len(), std::fs::metadata(dir.path().join("n.zip.part")).unwrap().len()), (6, 6000));
    }

    #[tokio::test]
    async fn a_site_that_says_no_still_answers() {
        assert!(answers(&http(), &serve_status("503 Service Unavailable")).await);
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/x.zip?a=1", l.local_addr().unwrap());
        drop(l);
        assert!(!answers(&http(), &url).await);
    }

    #[test]
    fn other_gamebanana_servers() {
        let at: Url = "https://filecache46.gamebanana.com/mods/vela_503c4.zip".parse().unwrap();
        let o = gb_other_servers(&at);
        assert_eq!(o.len(), GB_FILE_SERVERS.len() - 1);
        assert!(o.iter().all(|u| u.path() == "/mods/vela_503c4.zip" && u.host_str() != at.host_str()));
        assert!(o.iter().any(|u| u.as_str() == "https://filecache20.gamebanana.com/mods/vela_503c4.zip"));
        assert!(gb_other_servers(&"https://gamebanana.com/dl/1835701".parse().unwrap()).is_empty());
        assert!(gb_other_servers(&"https://github.com/x/y/releases/download/v1/a.zip".parse().unwrap()).is_empty());
    }

    /// A server that answers every request with `status` and no body.
    fn serve_status(status: &'static str) -> String {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let mut r = BufReader::new(s.try_clone().unwrap());
                loop {
                    let mut line = String::new();
                    if r.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" { break; }
                }
                let mut s = s;
                let _ = write!(s, "HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            }
        });
        format!("http://{addr}/mods/file.zip")
    }

    #[tokio::test]
    async fn a_missing_file_names_the_site_and_its_answer() {
        let dir = tempfile::tempdir().unwrap();
        let e = download(&http(), &serve_status("404 Not Found"), dir.path(), "m.zip", None, |_, _| true).await.err().unwrap();
        assert!(matches!(&e, Error::Site { status: 404, .. }), "{e}");
        assert_eq!(e.to_string(), "127.0.0.1 answered 404. m.zip didn't download");
        let e = download(&http(), &serve_status("200 OK\r\nContent-Type: text/html"), dir.path(), "m.zip", None, |_, _| true).await.err().unwrap();
        assert!(matches!(&e, Error::Site { status: 200, .. }), "{e}");
        assert!(std::fs::read_dir(dir.path()).unwrap().next().is_none());
        let e = download(&http(), &serve_status("429 Too Many Requests"), dir.path(), "m.zip", None, |_, _| true).await.err().unwrap();
        assert!(matches!(&e, Error::RateLimited { .. }), "{e}");
    }

    #[test]
    fn sites() {
        assert_eq!(site_of("https://gamebanana.com/dl/1835701"), "GameBanana");
        assert_eq!(site_of("https://filecache46.gamebanana.com/mods/x.zip"), "GameBanana");
        assert_eq!(site_of("https://github.com/x/y/releases/download/v1/a.zip"), "GitHub");
        assert_eq!(site_of("https://www.example.com/a.zip"), "example.com");
    }

    #[test]
    fn names() {
        assert_eq!(safe_file_name("ArchiveXL-4198-1-28-6.zip"), "ArchiveXL-4198-1-28-6.zip");
        assert_eq!(safe_file_name("a/b:c?.7z"), "a_b_c_.7z");
        assert_eq!(safe_file_name(" . "), "download.bin");
        // device names would reach the device, not a file
        assert_eq!(safe_file_name("con.zip"), "_con.zip");
        assert_eq!(safe_file_name("LPT1"), "_LPT1");
        assert_eq!(safe_file_name("console.zip"), "console.zip");
        let long = safe_file_name(&format!("{}.zip", "x".repeat(400)));
        assert!(long.chars().count() <= 150 && long.ends_with(".zip"), "{long}");
    }

    #[tokio::test]
    async fn a_file_with_the_wrong_hash_never_lands() {
        let body: &'static [u8] = b"not the file the site lists";
        let url = serve(body);
        let dir = tempfile::tempdir().unwrap();
        let e = download_noting(&http(), &url, dir.path(), "m.zip", None, Some("00112233445566778899aabbccddeeff"), |_, _| true, |_| {}).await.err().unwrap();
        assert_eq!(e.to_string(), DAMAGED);
        assert!(!dir.path().join("m.zip").exists() && !dir.path().join("m.zip.part").exists());
        // the right hash lands it, in any case
        let md5 = hex::encode(Md5::digest(body)).to_ascii_uppercase();
        let d = download_noting(&http(), &url, dir.path(), "m.zip", None, Some(&md5), |_, _| true, |_| {}).await.unwrap();
        assert_eq!(std::fs::read(&d.path).unwrap(), body);
    }

    #[tokio::test]
    async fn a_finished_download_never_replaces_a_file() {
        let body: &'static [u8] = b"new bytes";
        let url = serve(body);
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("m.zip"), "someone's file").unwrap();
        let d = download(&http(), &url, dir.path(), "m.zip", None, |_, _| true).await.unwrap();
        assert_eq!(d.path, dir.path().join("m (2).zip"));
        assert_eq!(std::fs::read_to_string(dir.path().join("m.zip")).unwrap(), "someone's file");
        assert_eq!(std::fs::read(&d.path).unwrap(), body);
    }
}
