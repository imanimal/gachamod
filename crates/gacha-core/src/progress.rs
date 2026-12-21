//! How far a long job is, for the tinted fill on the button that started it. A command runs its work inside
//! `scope("profile_activate", ...)`; the work calls `step(done, total)` as it goes, and `part` hands a slice of the
//! bar to one stage of it. The sink set at start (src-tauri lib.rs) sends each step to the window as
//! `work-progress` { key, value } with value 0..1. Work run outside a scope (a background scan) reports nothing.
use std::cell::RefCell;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

type Sink = Box<dyn Fn(&str, f64) + Send + Sync>;
static SINK: OnceLock<Sink> = OnceLock::new();

/// At most this often per job, so a loop over thousands of files doesn't flood the window.
const EVERY: Duration = Duration::from_millis(40);

struct Job {
    key: String,
    /// The slice of the whole bar that steps reported now fill.
    lo: f64,
    hi: f64,
    /// What was last sent, so the bar never moves back and tiny moves aren't sent.
    sent: f64,
    at: Option<Instant>,
}

thread_local! { static JOB: RefCell<Option<Job>> = const { RefCell::new(None) }; }

/// Where steps go. Set once at start.
pub fn set_sink(f: impl Fn(&str, f64) + Send + Sync + 'static) { let _ = SINK.set(Box::new(f)); }

/// How many jobs are moving or writing mod files right now.
static BUSY: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Held while files are being moved or written, so an app update or other idle-time work waits until it's done.
pub struct Busy(());
impl Drop for Busy { fn drop(&mut self) { BUSY.fetch_sub(1, std::sync::atomic::Ordering::SeqCst); } }

/// Mark this thread's work as busy until the returned guard drops.
pub fn hold() -> Busy {
    BUSY.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    Busy(())
}

/// Some job is moving or writing mod files.
pub fn busy() -> bool { BUSY.load(std::sync::atomic::Ordering::SeqCst) > 0 }

/// How many jobs (`scope`) are running now.
static JOBS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// A job the player started is still running (devtools waits with an automatic reload until it is done).
pub fn working() -> bool { JOBS.load(std::sync::atomic::Ordering::SeqCst) > 0 }

/// Run `f` as the job `key` (the command's name, which the UI listens for). Steps inside it fill 0..1.
pub fn scope<T>(key: &str, f: impl FnOnce() -> T) -> T {
    let before = JOB.with(|j| j.borrow_mut().replace(Job { key: key.to_string(), lo: 0.0, hi: 1.0, sent: 0.0, at: None }));
    // put the outer job back even when `f` panics
    struct Back(Option<Job>);
    impl Drop for Back {
        fn drop(&mut self) {
            JOBS.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
            let b = self.0.take();
            let _ = JOB.try_with(|j| if let Ok(mut j) = j.try_borrow_mut() { *j = b; });
        }
    }
    JOBS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let _back = Back(before);
    f()
}

/// Run `f` as the stage of the current job between `from` and `to` (0..1 of the caller's own slice): steps inside it
/// fill only that slice, and the bar is at `to` when it ends. Does nothing extra outside a job.
pub fn part<T>(from: f64, to: f64, f: impl FnOnce() -> T) -> T {
    let saved = JOB.with(|j| j.borrow_mut().as_mut().map(|job| {
        let (lo, hi) = (job.lo, job.hi);
        let w = hi - lo;
        job.lo = lo + w * from.clamp(0.0, 1.0);
        job.hi = lo + w * to.clamp(from.clamp(0.0, 1.0), 1.0);
        (lo, hi, job.hi)
    }));
    let out = f();
    if let Some((lo, hi, end)) = saved {
        JOB.with(|j| if let Some(job) = j.borrow_mut().as_mut() { job.lo = lo; job.hi = hi; });
        reach(end);
    }
    out
}

/// `done` of `total` things in the current stage are finished.
pub fn step(done: usize, total: usize) {
    if total == 0 { return; }
    let at = done.min(total) as f64 / total as f64;
    let v = JOB.with(|j| j.borrow().as_ref().map(|job| job.lo + (job.hi - job.lo) * at));
    if let Some(v) = v { reach(v); }
}

/// Move the whole job's bar to `v` (0..1).
fn reach(v: f64) {
    let Some(sink) = SINK.get() else { return };
    let send = JOB.with(|j| {
        let mut j = j.borrow_mut();
        let job = j.as_mut()?;
        let now = Instant::now();
        if v < job.sent + 0.01 || job.at.is_some_and(|t| now.duration_since(t) < EVERY) { return None; }
        job.sent = v;
        job.at = Some(now);
        Some((job.key.clone(), v.clamp(0.0, 1.0)))
    });
    if let Some((key, v)) = send { sink(&key, v); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_fill_their_slice() {
        // without a sink nothing is sent, but the slices still nest and restore
        scope("x", || {
            part(0.0, 0.5, || {
                JOB.with(|j| { let j = j.borrow(); let job = j.as_ref().unwrap(); assert_eq!((job.lo, job.hi), (0.0, 0.5)); });
                part(0.5, 1.0, || JOB.with(|j| { let j = j.borrow(); let job = j.as_ref().unwrap(); assert_eq!((job.lo, job.hi), (0.25, 0.5)); }));
            });
            JOB.with(|j| { let j = j.borrow(); let job = j.as_ref().unwrap(); assert_eq!((job.lo, job.hi), (0.0, 1.0)); });
        });
        JOB.with(|j| assert!(j.borrow().is_none()));
        step(1, 2);
    }
}
