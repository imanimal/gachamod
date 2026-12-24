//! How far a long job is, for the tinted fill on the button that started it and the numbers beside its words ("12 of
//! 24"). A command runs its work inside `scope("profile_activate", ...)`, and the work says how far it is as it goes:
//!   `each(mods)`          a loop over things a player knows (mods, files, characters): "12 of 24", with the work on one
//!                         of them kept inside its own share of the bar
//!   `count(done, total)`  the same said by hand, where there is no plain loop
//!   `step(done, total)`   weights that aren't things (bytes, rows): only the bar moves
//! `part` hands a slice of the bar to one stage, `aside` to one that is about other things than the job's words (the
//! rescan after an import), `share` to a call that does some of the things counted.
//! The sink set at start (src-tauri lib.rs) sends it to the window as `work-progress` { key, value, done, total }: value
//! is 0..1, `done` and `total` are null while the stage running now counts nothing. Work run outside a scope (a
//! background scan) reports nothing.
use std::cell::RefCell;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// So many done, of so many.
type Count = (usize, usize);
type Sink = Box<dyn Fn(&str, f64, Option<Count>) + Send + Sync>;
static SINK: OnceLock<Sink> = OnceLock::new();

/// At most this often per job, so a loop over thousands of files doesn't flood the window.
const EVERY: Duration = Duration::from_millis(40);

/// What a stage's counts are told as: all of its own things (0 to 1 of them), or a stretch of a bigger count.
#[derive(Clone, Copy)]
struct Tell { from: f64, to: f64, all: Option<usize> }

/// Where the steps reported now belong.
#[derive(Clone, Copy)]
struct Stage {
    /// The slice of the whole bar they fill.
    lo: f64,
    hi: f64,
    /// None: its counts only move the bar. It is the work on one of the things counted, or about other things (`aside`).
    tell: Option<Tell>,
    /// The numbers on screen are those of a stage around this one, and stay through it.
    held: bool,
}

struct Job {
    key: String,
    stage: Stage,
    /// The numbers to show now, None while the stage counts nothing.
    count: Option<Count>,
    /// What was last sent, so the bar never moves back and tiny moves aren't sent.
    sent: f64,
    told: Option<Count>,
    at: Option<Instant>,
}

thread_local! { static JOB: RefCell<Option<Job>> = const { RefCell::new(None) }; }

/// This thread's job, if it runs one.
fn with<T>(f: impl FnOnce(&mut Job) -> T) -> Option<T> { JOB.with(|j| j.borrow_mut().as_mut().map(f)) }

/// Where steps go. Set once at start.
pub fn set_sink(f: impl Fn(&str, f64, Option<Count>) + Send + Sync + 'static) { let _ = SINK.set(Box::new(f)); }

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
    let whole = Stage { lo: 0.0, hi: 1.0, tell: Some(Tell { from: 0.0, to: 1.0, all: None }), held: false };
    let before = JOB.with(|j| j.borrow_mut().replace(Job { key: key.to_string(), stage: whole, count: None, sent: 0.0, told: None, at: None }));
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
/// fill only that slice, and the bar is at `to` when it ends. The numbers of the stage before it go when it starts, and
/// its own go with it. Does nothing extra outside a job.
pub fn part<T>(from: f64, to: f64, f: impl FnOnce() -> T) -> T { stage(from, to, |s| s.tell, f) }

/// `part` for a stage about other things than the job's words say: the 300 mods an import's rescan reads next to
/// "Bringing in mods". What it counts moves the bar and isn't told.
pub fn aside<T>(from: f64, to: f64, f: impl FnOnce() -> T) -> T { stage(from, to, |_| None, f) }

fn stage<T>(from: f64, to: f64, tell: impl FnOnce(Stage) -> Option<Tell>, f: impl FnOnce() -> T) -> T {
    let Some(around) = enter(from, to, |s| Stage { tell: tell(s), ..s }) else { return f() };
    step(0, 1);
    let out = f();
    reach(1.0, true);
    leave(around);
    uncount();
    out
}

/// Run `f`, which does `n` of the `total` things this stage counts, once `before` of them are done: what it counts goes
/// on from there, and it fills their share of the bar.
pub fn share<T>(before: usize, n: usize, total: usize, f: impl FnOnce() -> T) -> T {
    let at = |k: usize| k as f64 / total.max(1) as f64;
    count(before, total);
    let around = enter(at(before), at(before + n), |s| Stage { held: true, tell: s.tell.map(|t| {
        let w = t.to - t.from;
        Tell { from: t.from + w * at(before), to: t.from + w * at(before + n), all: t.all.or(Some(total)) }
    }), ..s });
    let out = f();
    if let Some(s) = around { leave(s); }
    say(before + n, total, true);
    out
}

/// Go through `items`, things a player knows. Each one done is told as `count` does, the last one too however the loop
/// goes on, and what reports while one is worked on (its files copied) fills only that one's share of the bar.
pub fn each<I>(items: I) -> Each<I::IntoIter> where I: IntoIterator, I::IntoIter: ExactSizeIterator {
    let items = items.into_iter();
    Each { n: 0, total: items.len(), items, around: None }
}

pub struct Each<I> { items: I, n: usize, total: usize, around: Option<Stage> }

impl<I> Each<I> {
    /// The one worked on is done: back to the loop's own stage.
    fn done(&mut self) { if let Some(s) = self.around.take() { leave(s); } }
}

impl<I: Iterator> Iterator for Each<I> {
    type Item = I::Item;
    fn next(&mut self) -> Option<I::Item> {
        self.done();
        count(self.n, self.total);
        let item = self.items.next()?;
        let at = |k: usize| k as f64 / self.total.max(1) as f64;
        self.around = enter(at(self.n), at(self.n + 1), |s| Stage { tell: None, held: true, ..s });
        self.n += 1;
        Some(item)
    }
}

impl<I> Drop for Each<I> { fn drop(&mut self) { self.done(); } }

/// `done` of `total` things a player knows (mods, files, characters) are finished in the current stage: moves the bar
/// like `step`, and the window gets the numbers. One thing needs none.
pub fn count(done: usize, total: usize) { say(done, total, done >= total); }

/// `count`. `last`: the stage has no more to say, so this number goes out now.
fn say(done: usize, total: usize, last: bool) {
    if total == 0 { return; }
    let at = done.min(total) as f64 / total as f64;
    with(|job| if let Some(t) = job.stage.tell {
        let all = t.all.unwrap_or(total);
        let mut so_far = ((t.from + (t.to - t.from) * at) * all as f64 + 1e-6) as usize;
        // a second go over the same things doesn't count them down again
        if job.stage.held { so_far = so_far.max(job.count.filter(|c| c.1 == all).map_or(0, |c| c.0)); }
        job.count = (all > 1).then_some((so_far, all));
    });
    reach(at, last);
}

/// `done` of `total` in the current stage is finished, in weights that mean nothing to a player: only the bar moves.
pub fn step(done: usize, total: usize) {
    if total == 0 { return; }
    uncount();
    reach(done.min(total) as f64 / total as f64, false);
}

/// The stage running now counts nothing: the numbers on screen go, unless they are those of a stage around it.
fn uncount() { with(|job| if !job.stage.held { job.count = None; }); }

/// Make a slice of the current stage the current one, as `inner` says. Returns the stage around it.
fn enter(from: f64, to: f64, inner: impl FnOnce(Stage) -> Stage) -> Option<Stage> {
    with(|job| {
        let s = job.stage;
        let (w, from) = (s.hi - s.lo, from.clamp(0.0, 1.0));
        job.stage = inner(Stage { lo: s.lo + w * from, hi: s.lo + w * to.clamp(from, 1.0), ..s });
        s
    })
}

fn leave(around: Stage) { with(|job| job.stage = around); }

/// Move the bar to `at` (0..1) of the current stage, and tell the window when it shows something new.
fn reach(at: f64, last: bool) {
    let news = with(|job| {
        let v = job.stage.lo + (job.stage.hi - job.stage.lo) * at;
        let now = now();
        let counted = job.count != job.told;
        // the first and the last number of a stage, and taking them down, never wait their turn: the next step can be a
        // long while away, and the player would look at "23 of 24" until then
        let due = counted && (last || job.count.map(|c| c.1) != job.told.map(|c| c.1))
            // nor does the end of a stage: what comes next may be long and say nothing for a while, and the bar would
            // stand where the last step was in time
            || last && v >= job.sent + 0.01;
        let early = job.at.is_some_and(|t| now.duration_since(t) < EVERY);
        if !due && (early || !counted && v < job.sent + 0.01) { return None; }
        job.sent = v.clamp(job.sent, 1.0);
        job.told = job.count;
        job.at = Some(now);
        Some((job.key.clone(), job.sent, job.told))
    });
    let Some((key, v, count)) = news.flatten() else { return };
    #[cfg(test)]
    HEARD.with(|h| if let Some(h) = h.borrow_mut().as_mut() { h.push((v, count)); });
    if let Some(sink) = SINK.get() { sink(&key, v, count); }
}

fn now() -> Instant {
    #[cfg(test)]
    if let Some((t, step)) = CLOCK.get() { CLOCK.set(Some((t + step, step))); return t; }
    Instant::now()
}

#[cfg(test)]
thread_local! {
    static HEARD: RefCell<Option<Vec<(f64, Option<Count>)>>> = const { RefCell::new(None) };
    /// What a test takes for now, and how far that moves each time it is asked.
    static CLOCK: std::cell::Cell<Option<(Instant, Duration)>> = const { std::cell::Cell::new(None) };
}

/// What `f` tells the window as the job "test". The sink is one for the whole program, so a test listens to its own
/// thread here. Without `on_time` its clock stands still: after the first report only those that never wait go out,
/// however slow the PC is. With it they all do.
#[cfg(test)]
fn heard<T>(on_time: bool, f: impl FnOnce() -> T) -> (T, Vec<(f64, Option<Count>)>) {
    HEARD.with(|h| *h.borrow_mut() = Some(Vec::new()));
    CLOCK.set(Some((Instant::now(), if on_time { EVERY } else { Duration::ZERO })));
    let out = scope("test", f);
    CLOCK.set(None);
    (out, HEARD.with(|h| h.borrow_mut().take()).unwrap_or_default())
}

/// Run `f` as a job and check what the player sees: numbers of one total, from 0 up to all of it and never down, and a
/// bar that never moves back. Returns that total, 0 without numbers.
#[cfg(test)]
pub(crate) fn counted<T>(f: impl FnOnce() -> T) -> (T, usize) {
    let (out, said) = heard(true, f);
    let numbers: Vec<Count> = said.iter().filter_map(|s| s.1).collect();
    let all = numbers.last().map_or(0, |c| c.1);
    assert!(numbers.is_empty() || numbers[0].0 == 0 && numbers.last() == Some(&(all, all)), "{said:?}");
    assert!(numbers.windows(2).all(|w| w[0].0 <= w[1].0 && w[0].1 == w[1].1) && said.windows(2).all(|w| w[0].0 <= w[1].0), "{said:?}");
    (out, all)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slice() -> (f64, f64) { with(|job| (job.stage.lo, job.stage.hi)).unwrap() }

    fn numbers(said: &[(f64, Option<Count>)]) -> Vec<Option<Count>> { said.iter().map(|s| s.1).collect() }

    #[test]
    fn the_end_of_a_quick_stage_shows() {
        // files, then a long wait that counts nothing: the bar stands at the end of the files, not somewhere in them
        let ((), said) = heard(false, || { part(0.0, 0.7, || step(1, 10)); aside(0.7, 0.9, || step(1, 10)); });
        assert_eq!(said.last().map(|s| (s.0 * 100.0).round()), Some(90.0), "{said:?}");
    }

    /// Let the next report be on time.
    fn tick() { CLOCK.set(CLOCK.get().map(|(t, step)| (t + EVERY, step))); }

    #[test]
    fn parts_fill_their_slice() {
        scope("x", || {
            part(0.0, 0.5, || {
                assert_eq!(slice(), (0.0, 0.5));
                part(0.5, 1.0, || assert_eq!(slice(), (0.25, 0.5)));
            });
            assert_eq!(slice(), (0.0, 1.0));
            // the work on one item stays in its share, also when the loop stops early
            for n in each(0..4) {
                assert_eq!(slice(), (n as f64 / 4.0, (n + 1) as f64 / 4.0));
                if n == 2 { break; }
            }
            assert_eq!(slice(), (0.0, 1.0));
        });
        assert!(with(|_| ()).is_none());
        step(1, 2);
        assert_eq!(each([1, 2]).sum::<i32>() + share(0, 1, 2, || 1), 4);
    }

    #[test]
    fn counts_belong_to_their_stage() {
        let ((), said) = heard(false, || {
            part(0.0, 0.5, || for _ in each(0..4) {});
            part(0.5, 0.8, || for _ in each(0..2) {});
            // a stage with only weights, and one about other things
            part(0.8, 0.9, || step(1, 2));
            aside(0.9, 1.0, || for _ in each(0..300) { tick(); });
        });
        let said_numbers = numbers(&said);
        assert_eq!(said_numbers[..6], [Some((0, 4)), Some((4, 4)), None, Some((0, 2)), Some((2, 2)), None]);
        assert!(said_numbers.len() > 10 && said_numbers[6..].iter().all(Option::is_none), "{said:?}");
        for (n, at) in [(0, 0.0), (1, 0.5), (2, 0.5), (4, 0.8)] { assert!((said[n].0 - at).abs() < 1e-9, "{said:?}"); }
        assert!(said.windows(2).all(|w| w[0].0 <= w[1].0), "the bar moved back: {said:?}");
    }

    /// Nothing but the first and last count of a stage is on time here, so whatever a long next stage does, the player
    /// never looks at a count that stopped short.
    #[test]
    fn the_last_count_is_never_lost() {
        let ((), said) = heard(false, || {
            for n in 0..24 { count(n, 24); }
            tick();
            count(23, 24);
            count(24, 24);
        });
        assert_eq!(numbers(&said), [Some((0, 24)), Some((23, 24)), Some((24, 24))]);
        // the last one of a call that did some of them, and of one that found nothing to do
        let ((), said) = heard(false, || {
            share(0, 10, 24, || for _ in each(0..10) {});
            share(10, 4, 24, || {});
        });
        assert_eq!(numbers(&said), [Some((0, 24)), Some((10, 24)), Some((14, 24))]);
        // and they go for a stage that says nothing at all
        let ((), said) = heard(false, || {
            for _ in each(0..24) {}
            part(0.9, 1.0, || {});
        });
        assert_eq!(numbers(&said), [Some((0, 24)), Some((24, 24)), None]);
    }

    #[test]
    fn work_on_one_thing_keeps_the_count() {
        let ((), said) = heard(true, || for _ in each(0..2) {
            for _ in each(0..10) {}
            part(0.5, 1.0, || step(1, 2));
        });
        assert!(said.iter().all(|s| s.1.is_some_and(|c| c.1 == 2)), "{said:?}");
        assert!(said.iter().filter(|s| s.1 == Some((0, 2))).count() > 5, "the files of the first one move the bar: {said:?}");
        // one thing needs no numbers
        assert_eq!(numbers(&heard(true, || for _ in each(0..1) {}).1), [None]);
    }

    #[test]
    fn shares_add_up() {
        let ((), said) = heard(true, || {
            share(0, 3, 10, || { for _ in each(0..3) {} aside(0.5, 1.0, || for _ in each(0..99) {}); });
            // a share of a share: thirty files that count for seven of the ten, gone over twice
            share(3, 7, 10, || {
                share(0, 1, 2, || { for _ in each(0..30) {} for _ in each(0..30) {} });
                share(1, 1, 2, || {});
            });
        });
        let mut done: Vec<Option<Count>> = numbers(&said);
        done.dedup();
        assert_eq!(done, [0, 1, 2, 3, 4, 5, 6, 10].map(|n| Some((n, 10))), "{said:?}");
    }
}
