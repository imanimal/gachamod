//! When gachamod reloads a running game's mods by itself, and what it tells the windows about it (docs/ingame.md,
//! "Reloading by itself"). devtools.rs `watch` asks `next` for every game with changes waiting and does what it says.
//!
//! Only for what the player expects to see at once (`Memory::asked`): a change made in the menu over the game, "Show in
//! game", a profile that can't show without it. A fix, an install, an option or a repair of gachamod's own waits for the
//! player's reload key, and the title bar says so.
//! A change made in the menu goes in 1.2 s after the last one, so three mods in a row are one reload; the menu stays open.
//! Closing the menu before that reloads at once. What was asked for in gachamod's window waits until the player is back in
//! the game. Nothing is pressed while the game still reads its mods, and nothing at all when what is on
//! is what the game has (a mod turned off and on again). Owner: INGAME area.

use std::time::{Duration, Instant};

/// After the last change made in the menu.
const IN_MENU: Duration = Duration::from_millis(1200);
/// After the last change made anywhere else: its follow-ups (the scan, the menu's pictures) go in with it.
const ELSEWHERE: Duration = Duration::from_secs(2);
/// How long a load can take at most, for a game that doesn't say when it is done.
const LOADING: Duration = Duration::from_secs(10);
/// More reloads than this in a minute aren't a player's.
const A_MINUTE: usize = 8;

/// What the windows hear about a game's changes (event `mods-reload`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// It reloads by itself in a moment.
    Soon,
    /// It reloads when the player is back in the game, or closes the menu.
    Later,
    /// It doesn't by itself: "Reload" is off, or gachamod's keys can't reach the game. The player presses the key.
    Manual,
    /// The key is pressed, the game reads its mods.
    Loading,
    /// The game is back and shows them.
    Done,
    /// Nothing waits any more, without a reload: what is on is what the game has.
    Nothing,
}

impl Phase {
    pub fn name(self) -> &'static str {
        match self { Phase::Soon => "soon", Phase::Later => "later", Phase::Manual => "manual", Phase::Loading => "loading", Phase::Done => "done", Phase::Nothing => "nothing" }
    }
}

/// A game with changed files, as `next` needs to know it.
#[derive(Debug, Clone, Default)]
pub(super) struct Waiting {
    /// gachamod reloads by itself (`auto_reload_on`, or a reload that is owed, or "after each change").
    pub auto: bool,
    /// gachamod's keys can't reach the game.
    pub blocked: bool,
    /// Something differs from what the game loaded.
    pub needed: bool,
    /// The game is in front, or takes keys from the menu that is.
    pub reachable: bool,
    /// The menu over this game is open.
    pub menu: bool,
    /// The menu closed with changes waiting.
    pub closed: bool,
    /// Since the last change.
    pub since: Duration,
    /// A job of gachamod's still runs (a profile switch, a fix on several mods).
    pub working: bool,
    /// The game still reads its mods: it started just now, or a reload is under way.
    pub loading: bool,
    /// Reloads in the last minute.
    pub lately: usize,
}

/// What to do about them now: press the reload key, or nothing yet and what to say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Next { Press, Say(Phase) }

pub(super) fn next(w: &Waiting) -> Next {
    if !w.needed { return Next::Say(Phase::Nothing); }
    if w.blocked || !w.auto { return Next::Say(Phase::Manual); }
    if !w.reachable { return Next::Say(Phase::Later); }
    let rest = if w.closed { Duration::ZERO } else if w.menu { IN_MENU } else { ELSEWHERE };
    if w.working || w.loading || w.since < rest || w.lately >= A_MINUTE { return Next::Say(Phase::Soon); }
    Next::Press
}

/// What is remembered about a game between two looks.
#[derive(Debug, Clone, Default)]
pub(crate) struct Memory {
    pub game: String,
    /// Files changed, not only which mods are on: that always needs a reload.
    pub content: bool,
    /// Something that waits was changed in the menu over the game, or asked for with "Show in game".
    pub asked: bool,
    pub menu: bool,
    /// The menu closed with changes waiting, or the player asked for the rest of a profile.
    pub closed: Option<Instant>,
    /// When the key was pressed, and the game's count of loads before that.
    pub pressed: Vec<Instant>,
    pub before: Option<u32>,
    pub loading: bool,
    /// The names of the mods a reload was for, until it is done.
    pub names: Vec<String>,
    /// How long the last reload took (ms), 0 while that isn't known.
    pub took: u64,
    pub told: Option<(Phase, Vec<String>)>,
}
crate::live::shared_list!(memories, Memory);

pub(crate) fn with<T>(game: &str, f: impl FnOnce(&mut Memory) -> T) -> T {
    memories(|l| {
        let i = l.iter().position(|m| m.game == game).unwrap_or_else(|| { l.push(Memory { game: game.to_string(), ..Default::default() }); l.len() - 1 });
        f(&mut l[i])
    })
}

/// The player wants to see what waits in the game now: it reloads by itself for that (`auto_reload_on`).
pub fn ask(game: &str) { with(game, |m| m.asked = true); }

/// The menu over a game opened or closed (src-tauri overlay.rs).
pub fn menu_shows(game: &str, open: bool) {
    let waits = super::changes_wait(game);
    with(game, |m| {
        if m.menu && !open && waits { m.closed = Some(Instant::now()); }
        m.menu = open;
    });
}

/// The menu closed a moment ago: the game is about to have the keyboard again.
pub(super) fn closing(game: &str) -> bool { with(game, |m| m.closed.is_some_and(|t| t.elapsed() < Duration::from_secs(1))) }

/// Something is about to happen: changes wait with the menu open or just closed, or a game reads its mods.
pub(super) fn hurry() -> bool {
    let games: Vec<String> = memories(|l| l.iter().filter(|m| m.menu || m.closed.is_some() || m.loading).map(|m| m.game.clone()).collect());
    games.iter().any(|g| with(g, |m| m.loading) || super::changes_wait(g))
}

/// The game closed while it read its mods.
pub(super) fn closed(game: &str) {
    with(game, |m| (m.loading, m.names) = (false, Vec::new()));
    say(game, Phase::Nothing, Vec::new());
}

/// The games that read their mods now.
pub(crate) fn loading() -> Vec<String> { memories(|l| l.iter().filter(|m| m.loading).map(|m| m.game.clone()).collect()) }

/// The reload key was pressed. `loads`: the game's count of loads until now.
pub(crate) fn pressed(game: &str, loads: Option<u32>, names: Vec<String>) {
    with(game, |m| {
        m.pressed.push(Instant::now());
        (m.before, m.loading, m.closed, m.names) = (loads, true, None, names.clone());
    });
    say(game, Phase::Loading, names);
}

/// What a reload takes where none was seen yet.
const USUAL: Duration = Duration::from_secs(4);

/// How long this game's reload takes, going by the last one.
pub fn takes(game: &str) -> Duration { with(game, |m| if m.took == 0 { USUAL } else { Duration::from_millis(m.took) }) }

/// The same in whole seconds, for the windows.
pub fn seconds(game: &str) -> u32 { takes(game).as_millis().div_ceil(1000) as u32 }

/// A look at a game that reads its mods: done (true) once its count of loads moved, or after `LOADING` when it has none.
pub(super) fn look(game: &str, loads: Option<u32>) -> bool {
    let done = with(game, |m| {
        if !m.loading { return None; }
        let moved = match (m.before, loads) { (Some(b), Some(n)) => n > b, _ => false };
        if !moved && m.pressed.last().is_some_and(|p| p.elapsed() < LOADING) { return None; }
        if moved { if let Some(p) = m.pressed.last() { m.took = (p.elapsed().as_millis() as u64).max(1); } }
        m.loading = false;
        Some(std::mem::take(&mut m.names))
    });
    let Some(names) = done else { return false };
    say(game, Phase::Done, names);
    true
}

/// How often it was pressed in the last minute.
pub(super) fn lately(game: &str) -> usize {
    with(game, |m| { m.pressed.retain(|p| p.elapsed() < Duration::from_secs(60)); m.pressed.len() })
}

type Hook = Box<dyn Fn(&str, Phase, &[String]) + Send + Sync>;
static HOOK: std::sync::OnceLock<Hook> = std::sync::OnceLock::new();

/// Call `f(game, phase, names)` when what happens to a game's changes moves on. `names`: the mods it is about, empty when
/// it is about files gachamod can't name. Set once, by the app.
pub fn on_reload(f: impl Fn(&str, Phase, &[String]) + Send + Sync + 'static) { let _ = HOOK.set(Box::new(f)); }

/// Tell the windows, once for each change of what there is to say.
pub(super) fn say(game: &str, phase: Phase, names: Vec<String>) {
    let news = with(game, |m| {
        let now = Some((phase, names.clone()));
        // nothing was waiting, and nothing is
        if m.told == now || (phase == Phase::Nothing && matches!(m.told, None | Some((Phase::Done, _)))) { return false; }
        m.told = now;
        true
    });
    if news { if let Some(f) = HOOK.get() { f(game, phase, &names); } }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn waiting() -> Waiting { Waiting { auto: true, needed: true, reachable: true, since: Duration::from_secs(60), ..Default::default() } }

    #[test]
    fn a_change_in_the_menu_goes_in_a_moment_after_the_last_one() {
        let menu = |ms| next(&Waiting { menu: true, since: Duration::from_millis(ms), ..waiting() });
        assert_eq!((menu(0), menu(1100), menu(1200)), (Next::Say(Phase::Soon), Next::Say(Phase::Soon), Next::Press));
        // closed before that: at once
        assert_eq!(next(&Waiting { closed: true, since: Duration::from_millis(100), ..waiting() }), Next::Press);
        // from gachamod's own window: when the player is back in the game, and never sooner
        assert_eq!(next(&Waiting { reachable: false, ..waiting() }), Next::Say(Phase::Later));
        assert_eq!(next(&Waiting { since: Duration::from_millis(1500), ..waiting() }), Next::Say(Phase::Soon));
    }

    #[test]
    fn nothing_is_pressed_when_it_shouldnt_be() {
        assert_eq!(next(&Waiting { needed: false, ..waiting() }), Next::Say(Phase::Nothing));
        assert_eq!(next(&Waiting { auto: false, ..waiting() }), Next::Say(Phase::Manual));
        assert_eq!(next(&Waiting { blocked: true, ..waiting() }), Next::Say(Phase::Manual));
        for w in [Waiting { loading: true, ..waiting() }, Waiting { working: true, ..waiting() }, Waiting { lately: A_MINUTE, ..waiting() }] {
            assert_eq!(next(&w), Next::Say(Phase::Soon), "{w:?}");
            assert_eq!(next(&Waiting { closed: true, ..w }), Next::Say(Phase::Soon), "closing the menu doesn't change that");
        }
    }

    /// Ten seconds in steps of 100 ms: at which steps something changes, and when the menu closes. The steps a reload is at.
    fn play(changes: &[u32], closes: Option<u32>, load_takes: u32) -> Vec<u32> {
        let (mut last, mut waits, mut closed, mut loading_until, mut out) = (0, false, false, 0, Vec::new());
        for t in 0..100 {
            if changes.contains(&t) { (last, waits) = (t, true); }
            if closes == Some(t) && waits { closed = true; }
            if !waits { continue; }
            let w = Waiting { menu: closes.is_none_or(|c| t < c), closed, since: Duration::from_millis(100 * (t - last) as u64), loading: t < loading_until, lately: out.len(), ..waiting() };
            if next(&w) == Next::Press { out.push(t); (waits, closed, loading_until) = (false, false, t + load_takes); }
        }
        out
    }

    #[test]
    fn three_changes_are_one_reload() {
        assert_eq!(play(&[0, 6, 14], None, 40), [26], "1.2 s after the last");
        // the menu closed in between: at once, and what changes later waits for its own
        assert_eq!(play(&[0, 6], Some(9), 40), [9]);
        // one more while the game still reads the ones before: after that, once
        assert_eq!(play(&[0, 20, 30], None, 40), [12, 52]);
        assert_eq!(play(&[], None, 40), Vec::<u32>::new());
    }

    #[test]
    fn the_windows_hear_each_step_once() {
        let steps = || with("say-test", |m| m.told.clone());
        say("say-test", Phase::Nothing, vec![]);
        assert_eq!(steps(), None, "nothing was waiting");
        say("say-test", Phase::Soon, vec!["Coat".into()]);
        assert_eq!(steps(), Some((Phase::Soon, vec!["Coat".to_string()])));
        pressed("say-test", Some(4), vec!["Coat".into()]);
        assert_eq!(steps().unwrap().0, Phase::Loading);
        assert!(!look("say-test", Some(4)));
        assert_eq!(steps().unwrap().0, Phase::Loading, "the game still reads them");
        assert!(look("say-test", Some(5)));
        assert_eq!(steps(), Some((Phase::Done, vec!["Coat".to_string()])));
        say("say-test", Phase::Nothing, vec![]);
        assert_eq!(steps().unwrap().0, Phase::Done);
    }
}
