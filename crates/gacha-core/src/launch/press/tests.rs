use super::*;

const W: Waits = Waits { button: Duration::from_secs(60), again: Duration::from_secs(4), answer: Duration::from_secs(45), still: Duration::from_secs(20) };
fn sees(button: &str, on: bool, loading: Option<&str>) -> Seen { Seen { button: (!button.is_empty()).then(|| (button.into(), on)), loading: loading.map(String::from), asks: false } }

/// Plays what the launcher shows at each second: when the button got a press, and when it was left to the player first.
fn presses(shows: &[(u64, Seen)], until: u64) -> (Vec<u64>, Option<u64>) {
    let t0 = Instant::now();
    let (mut p, mut out, mut left) = (Presser::new(W, t0), Vec::new(), None);
    for s in 0..until {
        let seen = &shows.iter().rev().find(|(at, _)| *at <= s).expect("shows something from 0 on").1;
        match p.next(seen, t0 + Duration::from_secs(s)) { Next::Press => out.push(s), Next::GiveUp => { left = left.or(Some(s)); }, Next::Wait => {} }
    }
    (out, left)
}

#[test]
fn a_start_takes_one_press_as_soon_as_the_button_works() {
    let shows = [(0, sees("", false, None)), (3, sees("Checking", false, None)), (5, sees("Start", true, None)), (6, sees("Starting", false, None))];
    assert_eq!(presses(&shows, 30), (vec![5], None));
}

#[test]
fn a_press_that_came_too_early_is_made_again() {
    // the launcher draws its button itself: it always seems to take a press, also while the launcher still looks around
    assert_eq!(presses(&[(0, sees("Start", true, None)), (9, sees("Starting", true, None))], 12), (vec![0, 4, 8], None));
}

#[test]
fn an_update_is_loaded_then_the_game_starts() {
    // never a press while it moves: the button is Pause then
    let mut shows = vec![(0, sees("Update", true, None))];
    shows.extend((1..60).map(|s| (s, sees("Pause", true, Some(&format!("{s}% 12 MB/s"))))));
    // the button counts the files it checks, and that is no time to press it either
    shows.extend((60..70).map(|s| (s, sees(&format!("Checking {s}"), true, None))));
    shows.push((70, sees("Start", true, None)));
    shows.push((75, sees("Starting", false, None)));
    assert_eq!(presses(&shows, 80), (vec![0, 74], None));
}

#[test]
fn an_update_that_was_paused_goes_on() {
    let shows = [(0, sees("Resume", true, Some("40% paused"))), (21, sees("Pause", true, Some("41%"))), (22, sees("Start", true, None)), (27, sees("", false, None))];
    assert_eq!(presses(&shows, 40), (vec![20, 26], None));
}

#[test]
fn a_question_is_left_to_the_player_and_then_it_goes_on() {
    let asks = |button: &str| Seen { asks: true, ..sees(button, true, None) };
    let shows = [(0, sees("Start", true, None)), (2, asks("Start")), (30, sees("Start", true, None)), (36, sees("Starting", false, None))];
    assert_eq!(presses(&shows, 50), (vec![0, 34], Some(6)));
}

#[test]
fn what_never_answers_is_left_to_the_player() {
    let (on, left) = presses(&[(0, sees("Start", true, None))], 300);
    assert_eq!((on.first(), on.last(), left), (Some(&0), Some(&44), Some(45)), "and nothing is pressed after that");
    assert_eq!(presses(&[(0, sees("", false, None))], 300), (vec![], Some(60)), "a launcher without the button");
}

#[test]
fn percents() {
    for (words, is) in [("Updating 45.3% 12 MB/s", Some(45)), ("7%", Some(7)), ("更新中99.9%", Some(99)), ("100 %", None), ("12 MB/s", None), ("%", None), ("300%", None)] { assert_eq!(percent(words), is, "{words}"); }
}

#[test]
fn only_the_launcher_itself() {
    let p = |name: &str| is_launcher(&Proc { pid: 1, name: name.into() });
    assert!(p("SilverPalaceLauncherGlobal.exe") && p("silverpalacelauncherCN.exe") && p("SilverPalaceLauncherEpic.exe"));
    assert!(!p("SilverPalaceMonitorGlobal.exe") && !p("SilverPalaceClient.exe") && !p("Launcher.exe"));
}

/// Against a window like the launcher's (work/build/silver-palace/launcher.py says how): PRESS_PID is its program, PRESS_GAME a
/// file that is there once the game started.
#[test]
#[ignore]
fn against_a_window() {
    let (pid, game): (u32, _) = (std::env::var("PRESS_PID").unwrap().parse().unwrap(), std::path::PathBuf::from(std::env::var("PRESS_GAME").unwrap()));
    let (t0, said) = (Instant::now(), std::cell::RefCell::new(Vec::new()));
    let waits = Waits { button: Duration::from_secs(8), again: Duration::from_secs(2), answer: Duration::from_secs(7), still: Duration::from_secs(3) };
    let end = run(&|p| p.pid == pid && t0.elapsed() < Duration::from_secs(25), &|| game.exists(), waits, &|s| said.borrow_mut().push(s));
    println!("END {end:?} after {:.1} s, said {:?}", t0.elapsed().as_secs_f32(), said.borrow());
}
