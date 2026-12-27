//! The ways out of a game: Cancel for a start, Stop (asks the game to close, as the X of its window does), End task (ends its processes),
//! and what notices a game that doesn't respond. A crash at the start can leave the game's process behind, and then its launcher and
//! gachamod both think the game runs.
use super::{game_pids, processes, program_of, Proc};
use crate::error::{Error, Result};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// When the player stopped each game here.
static STOPPED: Mutex<Vec<(String, Instant)>> = Mutex::new(Vec::new());
/// Each game's last start here, and what it may still bring up when the player cancels it.
static STARTS: Mutex<Vec<(Start, Owed)>> = Mutex::new(Vec::new());
/// Games that don't respond now, as the watcher (devtools::watch) saw them last, and whether they have no window either.
static HUNG: Mutex<Vec<(&'static str, bool)>> = Mutex::new(Vec::new());

fn note_stop(game: &str) { if let Ok(mut s) = STOPPED.lock() { s.retain(|(x, _)| x != game); s.push((game.to_string(), Instant::now())); } }
/// The player stopped it after `then`, so its end is no news.
pub fn stopped_since(game: &str, then: Instant) -> bool { STOPPED.lock().is_ok_and(|s| s.iter().any(|(g, at)| g == game && *at > then)) }
/// The player pressed Play for it again after `then`.
pub(super) fn started_since(game: &str, then: Instant) -> bool { STARTS.lock().is_ok_and(|all| all.iter().any(|(s, _)| s.game == game && s.began > then)) }
pub fn hung(game: &str) -> bool { HUNG.lock().is_ok_and(|h| h.iter().any(|(g, _)| *g == game)) }
/// It hangs without a window: a crash, never a game that loads for long.
pub fn left_behind(game: &str) -> bool { HUNG.lock().is_ok_and(|h| h.iter().any(|(g, gone)| *g == game && *gone)) }
pub fn any_hung() -> bool { HUNG.lock().is_ok_and(|h| !h.is_empty()) }

/// One start of a game, which the player can give up with Cancel. Every wait on the way asks `given_up`, and so does whatever starts something.
#[derive(Debug, Clone, PartialEq)]
pub struct Start { pub game: String, began: Instant }
/// What a start handed to another program: for this long that one may still bring the game up, and only while `by` runs.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Owed { pub within: Duration, pub by: Option<&'static str> }

impl Start {
    pub fn of(game: &str) -> Self {
        let s = Start { game: game.to_string(), began: Instant::now() };
        if let Ok(mut all) = STARTS.lock() { all.retain(|(x, _)| x.game != game); all.push((s.clone(), Owed::default())); }
        s
    }
    pub fn given_up(&self) -> bool { stopped_since(&self.game, self.began) }
    fn is_last(&self) -> bool { STARTS.lock().is_ok_and(|all| all.iter().any(|(s, _)| s == self)) }
    /// It's out of gachamod's hands. Cancelled on the way there (an admin prompt was open): what comes of it is closed.
    pub fn handed(&self, owed: Owed) {
        if let Ok(mut all) = STARTS.lock() { for (s, o) in all.iter_mut() { if *s == *self { *o = owed; } } }
        if self.given_up() { self.clone().take_back(owed); }
    }
    /// Close the game if this start still brings it up. A newer start ends that.
    fn take_back(self, owed: Owed) {
        // tests never touch the PC's own processes
        if owed.within.is_zero() || cfg!(test) { return; }
        std::thread::spawn(move || {
            let up = || !game_pids(&processes(), &self.game).is_empty();
            // gone for a moment is XXMI Launcher starting itself again
            let seen = std::cell::Cell::new(Instant::now());
            let coming = || owed.by.is_none_or(|p| { if super::process_running(p) { seen.set(Instant::now()); } seen.get().elapsed() < Duration::from_secs(8) });
            if comes_up(owed.within, Duration::from_millis(300), &up, &coming, &|| self.is_last()) {
                if let Err(e) = stop(&self.game) { crate::logs::warn(format!("{} came up after its start was cancelled: {e}", self.game)); }
            }
        });
    }
}
/// Whether the game comes up within this time from the start that was cancelled. `coming`: something can still bring it. `ours`: no newer start.
pub(super) fn comes_up(within: Duration, every: Duration, up: &dyn Fn() -> bool, coming: &dyn Fn() -> bool, ours: &dyn Fn() -> bool) -> bool {
    let t0 = Instant::now();
    loop {
        // asked before the game: XXMI Launcher closes as the game comes up
        let more = coming() && t0.elapsed() < within;
        if up() { return ours(); }
        if !more || !ours() { return false; }
        std::thread::sleep(every);
    }
}

/// Give up a start: nothing gachamod waits for starts the game any more, and a game it already brought up is closed. The launchers stay open.
pub fn cancel(game: &str) -> Result<()> {
    if end_all(game)? { return Ok(()); }
    let last = STARTS.lock().ok().and_then(|all| all.iter().find(|(s, _)| s.game == game).cloned());
    if let Some((s, owed)) = last { s.take_back(owed); }
    Ok(())
}

/// How long a game gets to close by itself.
const PATIENCE: Duration = Duration::from_secs(8);
/// Ask the game to close, as the X of its window does, and wait for it. False when it's still there: it may ask the player something first,
/// or has no window to ask.
pub fn close(game: &str) -> Result<bool> {
    let g = crate::games::require_def(game)?;
    note_stop(game);
    let pids = game_pids(&processes(), game);
    if !pids.is_empty() {
        match crate::devtools::ask_to_close(&pids) { Some(true) => {} Some(false) => return Err(refused(g)), None => return Ok(false) }
    }
    let t0 = Instant::now();
    while !game_pids(&processes(), game).is_empty() {
        if t0.elapsed() >= PATIENCE { return Ok(false); }
        std::thread::sleep(Duration::from_millis(200));
    }
    crate::devtools::look_now();
    Ok(true)
}

/// The game's processes, and the small program that started it and waits for it, in a folder above (Silver Palace's "SilverPalaceClient.exe").
fn all_of(procs: &[Proc], game: &str) -> Vec<u32> {
    let mut pids = game_pids(procs, game);
    let Some(g) = crate::games::def(game) else { return pids };
    let at: Vec<PathBuf> = pids.iter().filter_map(|p| program_of(*p)).collect();
    for p in procs.iter().filter(|p| g.exe_names.iter().any(|e| super::name_matches(&p.name, e.rsplit('\\').next().unwrap_or(e)))) {
        let above = || program_of(p.pid).is_some_and(|own| own.parent().is_some_and(|dir| at.iter().any(|a| a.starts_with(dir))));
        if !pids.contains(&p.pid) && above() { pids.push(p.pid); }
    }
    pids
}

/// End the game at once, and wait until it is gone. Fine when it doesn't run.
pub fn stop(game: &str) -> Result<()> { end_all(game).map(|_| ()) }
/// Whether there was anything to end.
fn end_all(game: &str) -> Result<bool> {
    let g = crate::games::def(game).ok_or_else(|| Error::Invalid(format!("gachamod has no game {game}")))?;
    // first, so a start that is under way gives up
    note_stop(game);
    let pids = all_of(&processes(), game);
    if pids.is_empty() { return Ok(false); }
    let ended: Vec<End> = pids.iter().map(|p| end(*p)).collect();
    crate::logs::info(format!("Ended {game}: {ended:?}"));
    crate::devtools::look_now();
    if ended.contains(&End::Refused) { return Err(refused(g)); }
    if ended.contains(&End::Stays) { return Err(Error::Invalid(format!("{} didn't close. Restart the PC if Task Manager can't end it either", g.name))); }
    Ok(true)
}
fn refused(g: &crate::games::GameDef) -> Error {
    Error::Invalid(if crate::devtools::self_elevated() { format!("Windows didn't let gachamod stop {}. Its anti-cheat may protect it. End it in Task Manager, or restart the PC", g.name) }
        else { format!("{} runs as administrator, so gachamod can't stop it. Restart gachamod as administrator, then try again", g.name) })
}

#[derive(Debug, PartialEq)]
enum End { Gone, Refused, Stays }

#[cfg(windows)]
fn end(pid: u32) -> End {
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ACCESS_DENIED, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{OpenProcess, TerminateProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE};
    // SAFETY: the handle is checked before use and closed.
    unsafe {
        let h = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, 0, pid);
        if h.is_null() { return if GetLastError() == ERROR_ACCESS_DENIED { End::Refused } else { End::Gone }; }
        let asked = TerminateProcess(h, 1) != 0;
        let gone = WaitForSingleObject(h, if asked { 5000 } else { 0 }) == WAIT_OBJECT_0;
        CloseHandle(h);
        match (gone, asked) { (true, _) => End::Gone, (_, true) => End::Stays, _ => End::Refused }
    }
}
#[cfg(not(windows))]
fn end(pid: u32) -> End {
    let sent = std::process::Command::new("kill").args(["-9", &pid.to_string()]).status().is_ok_and(|s| s.success());
    if sent { End::Gone } else { End::Refused }
}

/// Every process's time on the processor so far. None when Windows doesn't say for one of them.
#[cfg(windows)]
fn worked(pids: &[u32]) -> Option<Duration> {
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME};
    use windows_sys::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    let mut all = 0u64;
    for pid in pids {
        // SAFETY: the handle is checked before use and closed; the four times are live locals.
        unsafe {
            let mut t: [FILETIME; 4] = std::mem::zeroed();
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, *pid);
            if h.is_null() { return None; }
            let [made, ended, kernel, user] = &mut t;
            let got = GetProcessTimes(h, made, ended, kernel, user) != 0;
            CloseHandle(h);
            if !got { return None; }
            for x in &t[2..] { all += (x.dwHighDateTime as u64) << 32 | x.dwLowDateTime as u64; }
        }
    }
    Some(Duration::from_nanos(all * 100))
}
#[cfg(not(windows))]
fn worked(_pids: &[u32]) -> Option<Duration> { None }

/// How long a game without a window may do nothing before it counts as hung. One that loads is busy.
const QUIET: Duration = Duration::from_secs(25);
/// How long a game's window may not answer, on top of the five seconds before Windows says so: a loading screen can block for a while.
const DEAF: Duration = Duration::from_secs(10);

/// What the watcher saw of the games that run.
#[derive(Default)]
pub struct Quiet {
    /// Without a window: since when it has done nothing, and its processor time then.
    still: HashMap<&'static str, (Duration, Instant)>,
    /// Since when its window doesn't answer.
    deaf: HashMap<&'static str, Instant>,
    /// Its window at the last look.
    windows: HashMap<&'static str, isize>,
}
impl Quiet {
    /// Look at the games that run. The ones that stopped responding, or respond again, since the last look.
    pub fn look(&mut self, procs: &[Proc], running: &[&'static str]) -> Vec<(&'static str, bool)> {
        self.still.retain(|g, _| running.contains(g));
        self.deaf.retain(|g, _| running.contains(g));
        self.windows.retain(|g, _| running.contains(g));
        let now: Vec<(&'static str, bool)> = running.iter().copied().filter_map(|g| {
            let (pids, at) = (game_pids(procs, g), Instant::now());
            let gone = self.hangs(g, (!crate::devtools::has_window(&pids)).then(|| worked(&pids)).flatten(), at);
            let deaf = crate::devtools::deaf(&pids, self.windows.entry(g).or_default());
            let frozen = self.freezes(g, deaf, at);
            (gone || frozen).then_some((g, gone))
        }).collect();
        let Ok(mut was) = HUNG.lock() else { return vec![] };
        let has = |l: &[(&'static str, bool)], g: &str| l.iter().any(|(x, _)| *x == g);
        let news = now.iter().filter(|(g, _)| !has(&was, g)).map(|(g, _)| (*g, true))
            .chain(was.iter().filter(|(g, _)| !has(&now, g) && running.contains(g)).map(|(g, _)| (*g, false))).collect();
        *was = now;
        news
    }
    /// `deaf`: its window doesn't answer. One answer starts the wait over.
    fn freezes(&mut self, game: &'static str, deaf: bool, now: Instant) -> bool {
        if !deaf { self.deaf.remove(game); return false; }
        now.saturating_duration_since(*self.deaf.entry(game).or_insert(now)) >= DEAF
    }
    /// `worked`: its processor time, None while it shows a window or when that isn't known.
    fn hangs(&mut self, game: &'static str, worked: Option<Duration>, now: Instant) -> bool {
        let Some(w) = worked else { self.still.remove(game); return false };
        let (then, since) = *self.still.entry(game).or_insert((w, now));
        let quiet = now.saturating_duration_since(since);
        // under two hundredths of one core
        if w.saturating_sub(then) > quiet / 50 + Duration::from_millis(60) { self.still.insert(game, (w, now)); return false; }
        quiet >= QUIET
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launch::TEST_PROCS;

    #[test]
    fn a_game_hangs_when_it_does_nothing_without_a_window() {
        let (mut q, t0) = (Quiet::default(), Instant::now());
        let at = |s: u64| t0 + Duration::from_secs(s);
        let ms = |n: u64| Some(Duration::from_millis(n));
        // loading: busy, without a window yet
        for s in 0..20 { assert!(!q.hangs("sp", ms(s * 3000), at(s * 3))); }
        // crashed: next to nothing from then on (measured: 0.02 s in 3 s)
        assert!(!q.hangs("sp", ms(57_020), at(60)) && !q.hangs("sp", ms(57_100), at(72)));
        assert!(q.hangs("sp", ms(57_240), at(90)));
        // a window after all
        assert!(!q.hangs("sp", None, at(93)) && !q.hangs("sp", ms(57_250), at(96)));
    }

    #[test]
    fn a_window_has_to_stay_deaf_and_one_answer_ends_it() {
        let (mut q, t0) = (Quiet::default(), Instant::now());
        let at = |s: u64| t0 + Duration::from_secs(s);
        // a loading screen that blocks for a while, answers for a moment and blocks again
        assert!(!q.freezes("ww", true, at(0)) && !q.freezes("ww", true, at(9)));
        assert!(!q.freezes("ww", false, at(10)));
        assert!(!q.freezes("ww", true, at(11)) && !q.freezes("ww", true, at(20)));
        // hangs, beside another game that doesn't
        assert!(q.freezes("ww", true, at(21)) && !q.freezes("zzz", false, at(21)));
        // and answers again
        assert!(!q.freezes("ww", false, at(22)) && !q.freezes("ww", true, at(23)));
    }

    #[test]
    fn a_cancelled_start_is_given_up_and_a_newer_one_isnt() {
        TEST_PROCS.with(|t| *t.borrow_mut() = Some(vec![]));
        let pause = || std::thread::sleep(Duration::from_millis(5));
        let first = Start::of("pgr");
        assert!(!first.given_up() && first.is_last());
        pause();
        cancel("pgr").unwrap();
        assert!(first.given_up());
        pause();
        let second = Start::of("pgr");
        assert!(!second.given_up() && second.is_last() && first.given_up() && !first.is_last());
        // what each handed over is kept for its own start only
        first.handed(Owed { within: Duration::from_secs(9), by: None });
        assert!(STARTS.lock().unwrap().iter().any(|(s, o)| *s == second && *o == Owed::default()));
        TEST_PROCS.with(|t| *t.borrow_mut() = None);
    }

    #[test]
    fn a_game_that_comes_up_after_the_cancel_is_closed_while_the_start_can_bring_it() {
        let ms = Duration::from_millis;
        let looks = |n: u32| { let left = std::cell::Cell::new(n); move || { left.set(left.get().saturating_sub(1)); left.get() == 0 } };
        assert!(comes_up(ms(5000), ms(1), &looks(5), &|| true, &|| true));
        // XXMI Launcher closes as the game comes up
        let open = looks(5);
        assert!(comes_up(ms(5000), ms(1), &looks(5), &|| !open(), &|| true));
        // it closed without a game, the time is over, or the player pressed Play again: whoever starts the game now means it
        assert!(!comes_up(ms(5000), ms(1), &looks(5), &|| false, &|| true));
        assert!(!comes_up(ms(20), ms(1), &|| false, &|| true, &|| true));
        assert!(!comes_up(ms(5000), ms(1), &looks(1), &|| true, &|| false));
    }

    #[cfg(windows)]
    #[test]
    fn a_process_ends_and_is_gone() {
        let mut child = std::process::Command::new("cmd.exe").args(["/c", "ping -n 60 127.0.0.1 >nul"]).spawn().unwrap();
        assert!(worked(&[child.id()]).is_some());
        assert_eq!(end(child.id()), End::Gone);
        assert_eq!(child.wait().unwrap().code(), Some(1));
        assert!(!crate::devtools::has_window(&[child.id()]));
    }
}
