//! How far a download or a long job is, on its way to the window. The work says so with every chunk and every file, hundreds of times a
//! second, and a page that draws each of them answers no press meanwhile. So these events go out at most every EVERY; a new step and the
//! end of one always do. Every "...-progress" event is sent from here.
use crate::runner::lk;
use serde::Serialize;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

/// About eight a second, as the download queue's own.
pub const EVERY: Duration = Duration::from_millis(125);

#[derive(Default)]
struct Pace { at: Option<Instant>, step: String, ended: bool }

impl Pace {
    /// Whether the report made at `now` goes out. `end`: `step` is through, which is told once.
    fn due(&mut self, now: Instant, step: &str, end: bool) -> bool {
        let new = self.at.is_none() || self.step != step;
        if !new && !(end && !self.ended) && self.at.is_some_and(|t| now.duration_since(t) < EVERY) { return false; }
        if new { self.step = step.into(); }
        self.ended = end;
        self.at = Some(now);
        true
    }
}

/// Sends the event it was made for, at that pace.
pub struct Teller { app: AppHandle, event: &'static str, pace: Mutex<Pace> }

impl Teller {
    pub fn new(app: &AppHandle, event: &'static str) -> Self { Teller { app: app.clone(), event, pace: Default::default() } }

    /// `step`: what it is about now, "" for a job of one step.
    pub fn tell(&self, step: &str, end: bool, what: impl Serialize + Clone) {
        if lk(&self.pace).due(Instant::now(), step, end) { let _ = self.app.emit(self.event, what); }
    }

    /// So many bytes of a download, as `{ part }`, null while nobody knows how many it has.
    pub fn part(&self, done: u64, all: u64) {
        self.tell("", all > 0 && done >= all, serde_json::json!({ "part": (all > 0).then(|| done as f64 / all as f64) }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the first set-up said in the tester's run: 4,148 reports in 22 seconds, most of them of one download.
    #[test]
    fn a_setup_tells_the_window_eight_times_a_second() {
        let (start, mut pace) = (Instant::now(), Pace::default());
        let steps = [("Asking GitHub", 1u32), ("Downloading XXMI Launcher", 4000), ("Unpacking", 1), ("Downloading ZZMI", 145), ("Writing", 1)];
        let (mut n, mut sent) = (0u32, Vec::new());
        for (step, reports) in steps {
            for k in 1..=reports {
                n += 1;
                if pace.due(start + Duration::from_secs(22) * n / 4148, step, k == reports) { sent.push((step, k)); }
            }
        }
        assert_eq!(n, 4148);
        assert!((100..=190).contains(&sent.len()), "{} events", sent.len());
        for (step, reports) in steps { assert!(sent.contains(&(step, 1)) && sent.contains(&(step, reports)), "{step}: its first or last report is missing"); }
    }

    #[test]
    fn the_end_is_told_once() {
        let (now, mut pace) = (Instant::now(), Pace::default());
        let sent = (0..500).filter(|i| pace.due(now, "", *i >= 100)).count();
        assert_eq!(sent, 2, "the first and the end");
    }

    /// A new place that sends progress by itself would bring the standing page back.
    #[test]
    fn no_progress_event_goes_round_this() {
        fn files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() { files(&p, out) } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("pace.rs") { out.push(p) }
            }
        }
        let mut all = Vec::new();
        files(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut all);
        let mut asked = 0;
        for p in all {
            for (i, line) in std::fs::read_to_string(&p).unwrap().lines().enumerate() {
                let sends = line.split("emit(").skip(1).any(|s| { let s = s.split(',').next().unwrap_or(""); s.contains("-progress") || s.contains("xxmi-setup") || s.contains("PROGRESS") || s.contains("FETCH") });
                // the queue's own (runner.rs) and a job's (gacha-core progress.rs) have a limit of their own
                assert!(!sends || line.contains("events::WORK_PROGRESS"), "{}:{}: {line}", p.display(), i + 1);
                asked += line.contains("Teller::new(") as usize;
            }
        }
        assert!(asked >= 8, "only {asked} places use it");
    }
}
