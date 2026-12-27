//! Starting a game that only starts from its own launcher (Silver Palace: the launcher hands the game a ticket, and
//! without one the game closes again). Play opens the launcher behind the other windows and this presses its one big
//! button for the player: for an update first when there is one, and for the start after it. It works as a screen reader
//! does, through UI Automation, and finds the button by its name in the program, so any language will do. What it can't
//! get past (a sign-in, a question) it leaves to the player: it brings the launcher to the front, presses nothing
//! meanwhile, and goes on once that is answered. Owner: SYSTEM area.
use super::{processes, Proc};
use std::time::{Duration, Instant};

/// How it goes, for the Play button.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Step {
    /// An update loads or unpacks, with how far it is when the launcher says so (percent).
    Updating(Option<u8>),
    /// The launcher waits for something only the player can do. It's in front now, and this goes on after it.
    NeedsYou,
    /// The launcher closed without the game.
    Closed,
    /// The game runs.
    Started,
    /// The player gave the start up (Cancel).
    Stopped,
}

/// How long to wait for what.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Waits {
    /// For the launcher's button to be there.
    pub button: Duration,
    /// Between two presses on a button that stays as it is: the first may come before the launcher is ready.
    pub again: Duration,
    /// For the game or an update, from the first press on or from the last change.
    pub answer: Duration,
    /// For an update that doesn't move, before the button (Resume then) gets a press.
    pub still: Duration,
}
const WAITS: Waits = Waits { button: Duration::from_secs(60), again: Duration::from_secs(4), answer: Duration::from_secs(45), still: Duration::from_secs(20) };
/// A launcher that changes what it says all the time and never starts anything is left to the player after this long.
const LONGEST: Duration = Duration::from_secs(600);

/// Silver Palace's launcher, whatever edition: SilverPalaceLauncherGlobal.exe, …CN.exe, …Epic.exe.
fn is_launcher(p: &Proc) -> bool { p.name.get(..20).is_some_and(|n| n.eq_ignore_ascii_case("SilverPalaceLauncher")) }

/// Press the launcher's button until the game of this start runs, on a thread of its own. `say` hears every step once. One at a time.
/// `keep` runs all the while (Silverium's files have to be there when the game starts).
pub fn until_it_runs(start: super::stop::Start, keep: impl Fn() + Send + 'static, say: impl Fn(Step) + Send + 'static) {
    use std::sync::atomic::{AtomicBool, Ordering};
    static BUSY: AtomicBool = AtomicBool::new(false);
    std::thread::spawn(move || {
        // one that was cancelled a moment ago is on its way out
        let t0 = Instant::now();
        while BUSY.swap(true, Ordering::SeqCst) {
            if start.given_up() || t0.elapsed() > Duration::from_secs(10) { return; }
            std::thread::sleep(Duration::from_millis(100));
        }
        let end = run(&is_launcher, &|| { let over = start.given_up() || super::running(&start.game); if !over { keep(); } over }, WAITS, &say);
        let end = if start.given_up() { Step::Stopped } else { end };
        crate::logs::info(format!("{}'s launcher: {end:?}", start.game));
        say(end);
        BUSY.store(false, Ordering::SeqCst);
    });
}

/// What the launcher's window shows.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Seen {
    /// The button is there: its words, and whether it takes a press.
    pub button: Option<(String, bool)>,
    /// The words beside an update that loads. None: nothing loads.
    pub loading: Option<String>,
    /// A question is open: a sign-in, a warning about the PC, what's new.
    pub asks: bool,
}

/// What to do next, from what was seen. Apart from the windows, so it can be tested without any.
pub(crate) struct Presser {
    waits: Waits,
    began: Instant,
    /// What it showed last, and since when.
    last: (Seen, Instant),
    /// The first and the last press since then.
    pressed: Option<(Instant, Instant)>,
    /// Left to the player: nothing gets a press until the launcher shows something else.
    left: bool,
}
#[derive(Debug, PartialEq)]
pub(crate) enum Next { Wait, Press, GiveUp }

impl Presser {
    pub fn new(waits: Waits, now: Instant) -> Self { Presser { waits, began: now, last: (Seen::default(), now), pressed: None, left: false } }

    pub fn next(&mut self, seen: &Seen, now: Instant) -> Next {
        if self.last.0 != *seen {
            // an update or an answered question starts the long wait over
            if seen.loading.is_some() || self.last.0.asks { self.began = now; }
            // the button answered, so what comes next gets its time before another press. The first press waits for nothing
            let fresh = self.pressed.is_none() && self.last.0.loading.is_none();
            self.last = (seen.clone(), now);
            self.pressed = if fresh { None } else { Some((now, now)) };
            self.left = false;
        }
        if self.left { return Next::Wait; }
        let same = now.duration_since(self.last.1);
        let ready = seen.button.as_ref().is_some_and(|(_, on)| *on);
        let next = if seen.asks {
            if same >= self.waits.again { Next::GiveUp } else { Next::Wait }
        } else if seen.loading.is_some() {
            // while an update loads the button is Pause: it only gets a press when nothing moves any more
            let since = self.pressed.map_or(self.last.1, |(_, at)| at.max(self.last.1));
            if ready && now.duration_since(since) >= self.waits.still { Next::Press } else { Next::Wait }
        } else {
            match self.pressed {
                _ if now.duration_since(self.began) >= LONGEST => Next::GiveUp,
                None if ready => Next::Press,
                None => if now.duration_since(self.began) >= self.waits.button { Next::GiveUp } else { Next::Wait },
                Some((first, _)) if now.duration_since(first) >= self.waits.answer => Next::GiveUp,
                Some((_, at)) => if ready && now.duration_since(at) >= self.waits.again { Next::Press } else { Next::Wait },
            }
        };
        match next {
            Next::Press => self.pressed = Some((self.pressed.map_or(now, |(first, _)| first), now)),
            Next::GiveUp => self.left = true,
            Next::Wait => {}
        }
        next
    }
}

/// The percent in "Updating 45.3% 12 MB/s".
pub(crate) fn percent(words: &str) -> Option<u8> {
    let before = &words[..words.find('%')?];
    let from = before.rfind(|c: char| !c.is_ascii_digit() && c != '.').map_or(0, |i| i + before[i..].chars().next().map_or(1, char::len_utf8));
    before[from..].parse::<f32>().ok().filter(|v| (0.0..=100.0).contains(v)).map(|v| v as u8)
}

#[cfg(windows)]
pub(crate) fn run(launcher: &dyn Fn(&Proc) -> bool, game: &dyn Fn() -> bool, waits: Waits, say: &dyn Fn(Step)) -> Step {
    let mut presser = Presser::new(waits, Instant::now());
    let (mut eyes, mut there, mut last) = (win::Eyes::new(), false, None);
    let mut gone: Option<Instant> = None;
    loop {
        if game() { return Step::Started; }
        let now = Instant::now();
        let pids: Vec<u32> = processes().iter().filter(|p| launcher(p)).map(|p| p.pid).collect();
        // it swaps itself for its new version during an update of its own
        if pids.is_empty() && !there && last == Some(Step::NeedsYou) { return Step::Closed; }
        if pids.is_empty() && there {
            if now.duration_since(*gone.get_or_insert(now)) > Duration::from_secs(8) { return Step::Closed; }
        } else { gone = None; }
        there |= !pids.is_empty();
        let seen = eyes.look(&pids);
        if let Some(words) = &seen.loading {
            let step = Step::Updating(percent(words));
            if last != Some(step) { say(step); last = Some(step); }
        }
        match presser.next(&seen, now) {
            Next::Press if game() => return Step::Started,
            Next::Press => { let how = eyes.press(); crate::logs::info(format!("Pressed \"{}\" in the game's launcher ({how})", seen.button.map(|b| b.0).unwrap_or_default())); }
            Next::GiveUp => { eyes.to_front(); say(Step::NeedsYou); last = Some(Step::NeedsYou); }
            Next::Wait => {}
        }
        std::thread::sleep(Duration::from_millis(120));
    }
}
#[cfg(not(windows))]
pub(crate) fn run(_launcher: &dyn Fn(&Proc) -> bool, _game: &dyn Fn() -> bool, _waits: Waits, _say: &dyn Fn(Step)) -> Step { Step::NeedsYou }

#[cfg(windows)]
mod win {
    use super::Seen;
    use std::time::{Duration, Instant};
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
    use windows::Win32::Graphics::Gdi::ScreenToClient;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Accessibility::{CUIAutomation8, IUIAutomation2, IUIAutomationElement, IUIAutomationInvokePattern, TreeScope_Subtree,
        UIA_ButtonControlTypeId, UIA_ClassNamePropertyId, UIA_InvokePatternId};
    use windows::Win32::UI::HiDpi::{SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
    use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetForegroundWindow, GetWindowThreadProcessId, IsIconic, IsWindowVisible, PostMessageW, SetForegroundWindow, SetWindowPos,
        ShowWindow, HWND_BOTTOM, HWND_TOP, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_RESTORE, SW_SHOWNOACTIVATE, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE};

    /// The launcher's button (Start, Update, Resume and Pause in one) and what shows an update, by their classes in the program.
    const BUTTON: &str = "GameStatusButton";
    const LOADING: &str = "DownloadInfoWidget";
    /// Its questions.
    const ASKS: [&str; 11] = ["HeSDKLoginDialog", "DeviceCheckDialog", "BIOSCheckDialog", "GPUDriverTipDialog", "GameRepaireDialog", "DownloadSelectPathDialog", "LocateGameDialog",
        "HConfigCloseDialog", "UpdateLogDialog", "GameSettingDialog", "HeSDKSettingDialog"];
    /// The launcher stays behind the other windows this long after it came up. Whoever gets it out later wants to see it.
    const BEHIND: Duration = Duration::from_secs(6);

    /// Sees and presses what is in the launcher's window.
    pub struct Eyes { uia: Option<IUIAutomation2>, windows: Vec<(isize, Instant)>, button: Option<(HWND, IUIAutomationElement)> }

    impl Eyes {
        pub fn new() -> Self {
            // SAFETY: COM on this thread, which only this module uses. Places count in real pixels, also where the program doesn't.
            let uia = unsafe {
                SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                CoCreateInstance::<_, IUIAutomation2>(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).ok()
            };
            // a launcher that hangs doesn't hold this up for the usual 20 s
            if let Some(u) = &uia { unsafe { let _ = u.SetConnectionTimeout(3000); let _ = u.SetTransactionTimeout(3000); } }
            Eyes { uia, windows: Vec::new(), button: None }
        }

        /// The first element of one of these classes in a window, itself included.
        fn find(&self, window: HWND, classes: &[&str]) -> Option<IUIAutomationElement> {
            let u = self.uia.as_ref()?;
            // SAFETY: COM calls on live interfaces; a window that is gone answers with an error.
            unsafe {
                let is: Vec<_> = classes.iter().map(|c| u.CreatePropertyCondition(UIA_ClassNamePropertyId, &VARIANT::from(*c)).ok()).collect();
                let any = if let [one] = &is[..] { one.clone()? } else { u.CreateOrConditionFromNativeArray(&is).ok()? };
                u.ElementFromHandle(window).ok()?.FindFirst(TreeScope_Subtree, &any).ok()
            }
        }

        pub fn look(&mut self, pids: &[u32]) -> Seen {
            let mut seen = Seen::default();
            self.button = None;
            for w in windows_of(pids) {
                let id = w.0 as isize;
                let since = match self.windows.iter().find(|(x, _)| *x == id) { Some((_, at)) => *at, None => { let now = Instant::now(); self.windows.push((id, now)); now } };
                // SAFETY: window calls on a handle from EnumWindows.
                unsafe {
                    if since.elapsed() < BEHIND {
                        // a minimized window has no places to press
                        if IsIconic(w).as_bool() { let _ = ShowWindow(w, SW_SHOWNOACTIVATE); }
                        let _ = SetWindowPos(w, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                    }
                    if let Some(b) = self.find(w, &[BUTTON]) {
                        let on = b.CurrentIsEnabled().is_ok_and(|v| v.as_bool());
                        seen.button = Some((self.words(&b), on));
                        self.button = Some((w, b));
                    }
                    if let Some(l) = self.find(w, &[LOADING]) { seen.loading = Some(self.words(&l)); }
                    seen.asks |= self.find(w, &ASKS).is_some();
                }
            }
            seen
        }

        /// All words in an element.
        fn words(&self, e: &IUIAutomationElement) -> String {
            let Some(u) = &self.uia else { return String::new() };
            // SAFETY: COM calls on live interfaces.
            unsafe {
                let Ok(all) = u.CreateTrueCondition().and_then(|c| e.FindAll(TreeScope_Subtree, &c)) else { return String::new() };
                (0..all.Length().unwrap_or(0)).filter_map(|i| all.GetElement(i).ok()?.CurrentName().ok()).map(|n| n.to_string()).filter(|n| !n.trim().is_empty()).collect::<Vec<_>>().join(" ")
            }
        }

        /// Press the button that `look` found: as a screen reader does if it is a real button. The launcher draws its own, which
        /// takes such a press and does nothing, so that one gets a click sent to the window: the player's pointer never moves.
        pub fn press(&self) -> &'static str {
            let Some((w, b)) = &self.button else { return "no button" };
            // SAFETY: COM calls on live interfaces, and messages to a handle from EnumWindows.
            unsafe {
                if b.CurrentControlType().is_ok_and(|t| t == UIA_ButtonControlTypeId) && b.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).and_then(|p| p.Invoke()).is_ok() { return "invoked"; }
                let Ok(r) = b.CurrentBoundingRectangle() else { return "no place" };
                let mut at = POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 };
                if r.right <= r.left || !ScreenToClient(*w, &mut at).as_bool() { return "no place"; }
                let l = LPARAM(((at.y as u16 as isize) << 16) | at.x as u16 as isize);
                for (m, held) in [(WM_MOUSEMOVE, 0), (WM_LBUTTONDOWN, 1), (WM_LBUTTONUP, 0)] { let _ = PostMessageW(Some(*w), m, WPARAM(held), l); }
                "clicked"
            }
        }

        /// The launcher's window in front, for the player.
        pub fn to_front(&self) {
            // SAFETY: window calls on a handle from EnumWindows.
            for (w, _) in &self.windows { unsafe {
                let w = HWND(*w as *mut _);
                if !IsWindowVisible(w).as_bool() { continue; }
                if IsIconic(w).as_bool() { let _ = ShowWindow(w, SW_RESTORE); }
                let _ = SetWindowPos(w, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
                if GetForegroundWindow() != w { let _ = SetForegroundWindow(w); }
            } }
        }
    }

    /// The visible top windows of these programs.
    fn windows_of(pids: &[u32]) -> Vec<HWND> {
        struct Search<'a> { pids: &'a [u32], out: Vec<HWND> }
        unsafe extern "system" fn each(w: HWND, l: LPARAM) -> BOOL {
            // SAFETY: `l` is the address of the Search that windows_of keeps alive during EnumWindows.
            unsafe {
                let s = &mut *(l.0 as *mut Search);
                let mut pid = 0;
                GetWindowThreadProcessId(w, Some(&mut pid));
                if s.pids.contains(&pid) && IsWindowVisible(w).as_bool() { s.out.push(w); }
            }
            true.into()
        }
        let mut s = Search { pids, out: Vec::new() };
        if !pids.is_empty() { unsafe { let _ = EnumWindows(Some(each), LPARAM(&mut s as *mut Search as isize)); } }
        s.out
    }
}

#[cfg(test)]
mod tests;
