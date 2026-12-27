//! What the programs gachamod puts into a game have in common (silverium.rs, anomaly.rs, sigcheck.rs): files known by their
//! sha256, the places they were put in, and questions to the one in the running game. Owner: LIBRARY area.
use crate::error::{Error, Result};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub(super) fn sha(b: &[u8]) -> String { hex::encode(Sha256::digest(b)) }
/// The file there is exactly this one.
pub(super) fn is_it(at: &Path, len: u64, sha256: &str) -> bool { std::fs::metadata(at).is_ok_and(|m| m.len() == len) && std::fs::read(at).is_ok_and(|b| sha(&b) == sha256) }

/// Load one file, and refuse any other than the one that was checked. `so_far`: how much of it is here.
pub(super) async fn load(http: &reqwest::Client, url: &str, name: &str, len: u64, sha256: &str, so_far: impl Fn(u64) + Send + Sync) -> Result<Vec<u8>> {
    let mut answer = http.get(url).send().await?.error_for_status()?;
    let mut b = Vec::with_capacity(len as usize);
    while let Some(part) = answer.chunk().await? {
        b.extend_from_slice(&part);
        if b.len() as u64 > len { break; }
        so_far(b.len() as u64);
    }
    if sha(&b) == sha256 { Ok(b) } else { Err(not_it(name)) }
}
pub(super) fn not_it(name: &str) -> Error { Error::Invalid(format!("{name} isn't the file gachamod checked, so it wasn't used")) }

/// The folders something was put in, a line each in gachamod's own folder (also for the uninstaller, src-setup jobs.rs). More than
/// one when the game has an HD and an FHD copy, or moved.
pub(super) fn places(note: &Path) -> std::io::Result<Vec<PathBuf>> {
    let b = crate::xxmi::read_there(note)?.unwrap_or_default();
    Ok(String::from_utf8_lossy(&b).lines().filter(|l| !l.trim().is_empty()).map(|l| PathBuf::from(l.trim())).collect())
}
pub(super) fn set_places(note: &Path, all: &[PathBuf]) -> std::io::Result<()> {
    if all.is_empty() { return if note.exists() { std::fs::remove_file(note) } else { Ok(()) }; }
    std::fs::write(note, all.iter().map(|p| p.to_string_lossy().into_owned()).collect::<Vec<_>>().join("\n"))
}

/// One question to a program in the running game and its answer, a line of JSON. On a thread of its own, since a game that is
/// loading may not answer at all.
pub(super) fn ask(pipe: &str, what: String, wait: Duration) -> std::result::Result<Value, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    let pipe = pipe.to_string();
    std::thread::spawn(move || {
        let _ = tx.send((|| {
            let t0 = Instant::now();
            let mut pipe = loop {
                match std::fs::OpenOptions::new().read(true).write(true).open(&pipe) {
                    Ok(p) => break p,
                    // every end is in use for a moment
                    Err(e) if e.raw_os_error() == Some(231) && t0.elapsed() < Duration::from_secs(1) => std::thread::sleep(Duration::from_millis(20)),
                    // Anomaly's line is closed and made anew after every answer: for a moment there is none, just when the next question comes
                    Err(e) if e.raw_os_error() == Some(2) && t0.elapsed() < GAP => std::thread::sleep(Duration::from_millis(5)),
                    Err(e) if e.raw_os_error() == Some(2) => return Err(NOT_THERE.into()),
                    Err(e) => return Err(e.to_string()),
                }
            };
            pipe.write_all(what.as_bytes()).map_err(|e| e.to_string())?;
            let (mut out, mut part) = (Vec::new(), [0u8; 8192]);
            while !out.contains(&b'\n') {
                match pipe.read(&mut part) { Ok(0) => break, Ok(n) => out.extend_from_slice(&part[..n]), Err(_) if !out.is_empty() => break, Err(e) => return Err(e.to_string()) }
            }
            serde_json::from_slice(&out).map_err(|e| e.to_string())
        })());
    });
    rx.recv_timeout(wait).unwrap_or_else(|_| Err(NO_ANSWER.into()))
}

/// A line that is gone for longer than this isn't made anew.
const GAP: Duration = Duration::from_millis(150);
/// Nobody listens there: the program isn't in the game, or not yet.
const NOT_THERE: &str = "not there";
/// It listens and said nothing in time: it is busy with the last change, or the game is.
pub(super) const NO_ANSWER: &str = "no answer";

/// Why a switcher can't take a change right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Away { NotThere, Busy }

/// Greet it until it is ready, for as long as `patience`: a switch, and drawing the character again, keep it from answering for
/// seconds. `ready`: what its answer says, None when this isn't the program or the game it should be.
pub(super) fn greet(patience: Duration, ask: &dyn Fn(Duration) -> std::result::Result<Value, String>, ready: &dyn Fn(&Value) -> Option<bool>) -> std::result::Result<Value, Away> {
    let t0 = Instant::now();
    loop {
        match ask(Duration::from_millis(1500)) {
            Ok(v) => match ready(&v) { Some(true) => return Ok(v), None => return Err(Away::NotThere), Some(false) => {} },
            Err(e) if e == NOT_THERE => return Err(Away::NotThere),
            Err(_) => {}
        }
        if t0.elapsed() >= patience { return Err(Away::Busy); }
        std::thread::sleep(Duration::from_millis(200));
    }
}
