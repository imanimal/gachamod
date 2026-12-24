//! How a start goes: one line in the log says when each step came, so a slow one shows where its time went, and what
//! can wait does until the page's opening is over.
//!
//! The window's own thread answers every request its page makes. From the moment the window is made it must stay free:
//! no waiting for the database, no files, no registry (setup() in lib.rs). Work that isn't needed for the first page goes in
//! `later`. Owner: SHELL area.

use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// The steps so far, in ms from the program's start.
static STEPS: Mutex<Vec<(String, f64)>> = Mutex::new(Vec::new());
static OVER: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());
/// What waits for the opening goes ahead without it after this long (no window, a page that didn't load).
const LONGEST: Duration = Duration::from_secs(20);

/// When Windows started this program, by the clock `Instant` uses and as ms since 1970.
fn began() -> (Instant, f64) {
    static BEGAN: OnceLock<(Instant, f64)> = OnceLock::new();
    *BEGAN.get_or_init(|| {
        let (now, wall) = (Instant::now(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64() * 1000.0));
        let ago = age_ms().unwrap_or(0.0).clamp(0.0, 600_000.0);
        (now.checked_sub(Duration::from_secs_f64(ago / 1000.0)).unwrap_or(now), wall - ago)
    })
}

/// How long ago this program started.
fn age_ms() -> Option<f64> {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::FILETIME;
        use windows::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime;
        use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
        let (mut made, mut a, mut b, mut c) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        let n = |f: FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64;
        // SAFETY: plain reads into locals
        unsafe {
            GetProcessTimes(GetCurrentProcess(), &mut made, &mut a, &mut b, &mut c).ok()?;
            Some((n(GetSystemTimePreciseAsFileTime()) - n(made)) / 10_000.0)
        }
    }
    #[cfg(not(windows))]
    { None }
}

/// A step of the start is reached now.
pub fn mark(step: &str) {
    let at = began().0.elapsed().as_secs_f64() * 1000.0;
    let mut s = STEPS.lock().unwrap_or_else(|e| e.into_inner());
    if s.len() < 40 && !s.iter().any(|(n, _)| n == step) { s.push((step.to_string(), at)); }
}

/// What the page saw of the start (src/splash/splash.ts): its steps as ms since 1970, and how the opening's frames came.
#[derive(serde::Deserialize)]
pub struct Page { #[serde(default)] steps: Vec<(String, f64)>, #[serde(default)] opening: Option<Opening> }
#[derive(serde::Deserialize)]
struct Opening {
    id: String,
    from: f64,
    to: f64,
    frames: u32,
    /// The longest wait between two frames, and each over 34 ms, as [ms, ms into the opening].
    longest: f64,
    #[serde(default)]
    slow: Vec<(f64, f64)>,
    /// A click or key took it off early.
    #[serde(default)]
    hurried: bool,
}

/// The opening is over, or there was none.
#[tauri::command]
pub async fn start_done(page: Page) {
    let zero = began().1;
    let mut all = STEPS.lock().unwrap_or_else(|e| e.into_inner()).clone();
    all.extend(page.steps.into_iter().take(20).map(|(n, t)| (n.chars().take(40).collect(), t - zero)));
    all.sort_by(|a, b| a.1.total_cmp(&b.1));
    if first_time() { gacha_core::logs::info(line(&all, page.opening.as_ref(), zero, away())); }
    over();
}

/// Only the first page of a run tells how the start went; one reloaded later doesn't.
fn first_time() -> bool { !*OVER.0.lock().unwrap_or_else(|e| e.into_inner()) }

#[cfg(windows)]
fn away() -> u64 { crate::firstscreen::away() }
#[cfg(not(windows))]
fn away() -> u64 { 0 }

fn line(steps: &[(String, f64)], opening: Option<&Opening>, zero: f64, away: u64) -> String {
    let s = |ms: f64| format!("{:.2}", ms / 1000.0);
    let mut out = format!("Start in seconds: {}", steps.iter().map(|(n, t)| format!("{n} {}", s(*t))).collect::<Vec<_>>().join(", "));
    if let Some(o) = opening {
        out.push_str(&format!(", opening {} from {} to {} ({} frames, longest {:.0} ms", o.id.chars().take(20).collect::<String>(), s(o.from - zero), s(o.to - zero), o.frames, o.longest));
        if !o.slow.is_empty() { out.push_str(&format!("; over 34 ms: {}", o.slow.iter().take(8).map(|(d, at)| format!("{d:.0} at {at:.0}")).collect::<Vec<_>>().join(", "))); }
        out.push_str(if o.hurried { ", ended by a click or key)" } else { ")" });
    }
    if away > 0 { out.push_str(&format!(". The window's thread was away {away} ms at most")); }
    out
}

fn over() {
    *OVER.0.lock().unwrap_or_else(|e| e.into_inner()) = true;
    OVER.1.notify_all();
}

/// Run `job` once the opening is over, off the window's thread and behind everything else: work a start sets off that the
/// first page doesn't need.
pub fn later(name: &str, job: impl FnOnce() + Send + 'static) {
    let _ = std::thread::Builder::new().name(name.into()).spawn(move || {
        #[cfg(windows)]
        unsafe {
            use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_LOWEST};
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST);
        }
        let g = OVER.0.lock().unwrap_or_else(|e| e.into_inner());
        drop(OVER.1.wait_timeout_while(g, LONGEST, |over| !*over));
        // the first page's own reads come first
        std::thread::sleep(Duration::from_millis(1500));
        job();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_line_says_how_the_start_went() {
        let steps = vec![("window".to_string(), 160.4), ("app drawn".to_string(), 1412.0)];
        let o = Opening { id: "zzz".into(), from: 11_700.0, to: 12_900.0, frames: 71, longest: 41.2, slow: vec![(41.2, 310.0)], hurried: false };
        assert_eq!(line(&steps, Some(&o), 10_000.0, 45),
            "Start in seconds: window 0.16, app drawn 1.41, opening zzz from 1.70 to 2.90 (71 frames, longest 41 ms; over 34 ms: 41 at 310). The window's thread was away 45 ms at most");
        assert_eq!(line(&steps[..1], None, 0.0, 0), "Start in seconds: window 0.16");
    }

    #[test]
    fn a_step_counts_from_the_programs_start() {
        mark("a step of the test");
        mark("a step of the test");
        let s = STEPS.lock().unwrap();
        let mine: Vec<_> = s.iter().filter(|(n, _)| n == "a step of the test").collect();
        assert!(mine.len() == 1 && mine[0].1 >= 0.0);
    }
}
