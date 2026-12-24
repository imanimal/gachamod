//! What a press of the key that opens and closes the menu over the game means (src-tauri overlay.rs). The player goes by
//! what is on screen: with no menu there, every press asks for one, however late gachamod gets to it, and only a press
//! made with the menu in view closes it. Owner: INGAME area.

use std::time::{Duration, Instant};

/// A press this soon after the menu came up was still meant to open it.
const QUICK: Duration = Duration::from_millis(250);
/// The same after a slow opening, when players press again and again.
const SLOW: Duration = Duration::from_millis(900);
/// An opening that took longer than this was slow.
const SLOW_FROM: Duration = Duration::from_millis(400);
/// A press this soon after the menu went away was still meant to close it.
const GONE: Duration = Duration::from_millis(150);
/// The next press tries again when the menu hasn't shown for this long.
const STUCK: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy)]
enum At { Shut(Option<Instant>), Opening { asked: Instant, tried: Instant }, Open { seen: Instant, slow: bool } }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press { Open, Close, Nothing }

#[derive(Debug)]
pub struct Presses(At);

impl Presses {
    #[allow(clippy::new_without_default)]
    pub const fn new() -> Presses { Presses(At::Shut(None)) }

    /// `at`: when the key went down, which can be long before `now` on a busy PC.
    pub fn press(&mut self, at: Instant, now: Instant) -> Press {
        match self.0 {
            At::Shut(Some(gone)) if at < gone + GONE => Press::Nothing,
            At::Shut(_) => { self.0 = At::Opening { asked: at, tried: now }; Press::Open }
            At::Opening { asked, tried } if now.saturating_duration_since(tried) > STUCK => { self.0 = At::Opening { asked, tried: now }; Press::Open }
            At::Opening { .. } => Press::Nothing,
            At::Open { seen, slow } => if at < seen + if slow { SLOW } else { QUICK } { Press::Nothing } else { Press::Close },
        }
    }

    /// The menu is drawn on screen.
    pub fn seen(&mut self, now: Instant) {
        if let At::Opening { asked, .. } = self.0 { self.0 = At::Open { seen: now, slow: now.saturating_duration_since(asked) > SLOW_FROM }; }
    }

    /// The menu left the screen, by the key or in any other way.
    pub fn gone(&mut self, now: Instant) {
        if !matches!(self.0, At::Shut(_)) { self.0 = At::Shut(Some(now)); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration { Duration::from_millis(n) }

    #[test]
    fn one_press_opens_and_the_next_closes() {
        let (t, mut p) = (Instant::now(), Presses::new());
        assert_eq!(p.press(t, t), Press::Open);
        p.seen(t + ms(60));
        assert_eq!(p.press(t + ms(700), t + ms(700)), Press::Close);
        p.gone(t + ms(710));
        assert_eq!(p.press(t + ms(1200), t + ms(1200)), Press::Open);
    }

    // the owner's case: an install keeps gachamod busy, and twelve impatient presses
    #[test]
    fn presses_before_the_menu_shows_never_close_it() {
        let (t, mut p) = (Instant::now(), Presses::new());
        assert_eq!(p.press(t, t), Press::Open);
        for i in 1..12 { assert_eq!(p.press(t + ms(i * 200), t + ms(i * 200)), Press::Nothing); }
        p.seen(t + ms(2500));
        // the last ones of the burst, made before the eyes and the finger caught up
        for i in [2550, 2750, 2950, 3150] { assert_eq!(p.press(t + ms(i), t + ms(i)), Press::Nothing); }
        assert_eq!(p.press(t + ms(3600), t + ms(3600)), Press::Close);
    }

    #[test]
    fn presses_that_arrive_late_count_by_when_they_were_made() {
        let (t, mut p) = (Instant::now(), Presses::new());
        // everything stood still for three seconds, then all of it arrives at once
        let late = t + ms(3000);
        assert_eq!(p.press(t, late), Press::Open);
        assert_eq!(p.press(t + ms(400), late + ms(1)), Press::Nothing);
        p.seen(late + ms(80));
        for i in [800, 1200, 2900] { assert_eq!(p.press(t + ms(i), late + ms(2000)), Press::Nothing); }
    }

    #[test]
    fn a_close_that_takes_long_isnt_opened_again_by_the_presses_waiting() {
        let (t, mut p) = (Instant::now(), Presses::new());
        p.press(t, t);
        p.seen(t + ms(50));
        assert_eq!(p.press(t + ms(1000), t + ms(1000)), Press::Close);
        p.gone(t + ms(3000));
        for i in [1300, 1900, 2900] { assert_eq!(p.press(t + ms(i), t + ms(3010)), Press::Nothing); }
        assert_eq!(p.press(t + ms(3300), t + ms(3300)), Press::Open);
    }

    #[test]
    fn a_menu_that_never_shows_is_tried_again() {
        let (t, mut p) = (Instant::now(), Presses::new());
        assert_eq!(p.press(t, t), Press::Open);
        assert_eq!(p.press(t + ms(4000), t + ms(4000)), Press::Nothing);
        assert_eq!(p.press(t + ms(5200), t + ms(5200)), Press::Open);
        assert_eq!(p.press(t + ms(5400), t + ms(5400)), Press::Nothing);
    }

    #[test]
    fn a_window_that_is_drawn_while_shut_changes_nothing() {
        let (t, mut p) = (Instant::now(), Presses::new());
        p.seen(t);
        p.gone(t);
        assert_eq!(p.press(t, t), Press::Open);
    }
}
