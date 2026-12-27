//! The on-screen recorder, for finding out where the app gets wrong who is on screen in a game. Off unless the setting
//! "live.onScreenLog" is "1" (the developer console's `onscreen on`). While on, "<logs>/onscreen.log" gets a line, with
//! the time to the millisecond, each time the detector's answer changes and each time the menu or key list key is
//! pressed: the characters the game marked on screen (`$o<group>`, live/menu.rs CommandListOnScreen), those without a mod
//! that switches in game (`$w<i>`), the one that came on screen last, the saved values behind them and when the game saved them. Played next to a screen recording, the
//! times show where the detector and the screen part. Past 2 MB it becomes onscreen.old.log. Owner: INGAME area.

use crate::db::Db;
use std::path::PathBuf;

pub const SETTING: &str = "live.onScreenLog";
const FILE: &str = "onscreen.log";
const OLD: &str = "onscreen.old.log";
const MAX: u64 = 2_000_000;

/// The recorder is on.
pub fn on(db: &Db) -> bool { db.setting(SETTING).ok().flatten().as_deref() == Some("1") }

/// Where the lines go.
pub fn path() -> Option<PathBuf> { crate::logs::dir().map(|d| d.join(FILE)) }

fn write(text: &str) {
    let Some(file) = path() else { return };
    let Some(old) = crate::logs::dir().map(|d| d.join(OLD)) else { return };
    let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f");
    crate::logs::append_capped(&file, &old, MAX, format!("{now} {text}\r\n").as_bytes());
}

/// Note what the detector says in `game` now, and why the line was written ("on screen changed", "menu key"). Nothing
/// while the recorder is off.
pub fn note(db: &Db, game: &str, why: &str) {
    if !on(db) { return; }
    write(&format!("{game} {why}: {}", state(db, game)));
}

/// What the detector says now, from the game's saved values.
fn state(db: &Db, game: &str) -> String {
    let (groups, others): (Vec<(u32, String)>, Vec<String>) = crate::live::info(db, game).map(|i| (i.groups.into_iter().map(|g| (g.group, g.character)).collect(), i.others)).unwrap_or_default();
    let Ok(imp) = crate::games::importer_dir(db, game) else { return "no importer folder".into() };
    let saved = crate::ini::user_values(&imp, "gachamod\\live\\");
    let at = std::fs::metadata(imp.join("d3dx_user.ini")).and_then(|m| m.modified()).ok()
        .map(|t| chrono::DateTime::<chrono::Local>::from(t).format("%H:%M:%S%.3f").to_string());
    let mut line = describe(&groups, &others, &saved);
    line.push_str(&format!("; the game saved at {}", at.as_deref().unwrap_or("never")));
    if !crate::launch::running(game) { line.push_str("; the game isn't running"); }
    line
}

/// One line from the groups (number, character), who else is there (`others`) and the saved values under gachamod\live\:
/// who is marked on screen, who came on screen last, then the raw `o<group>`, `last` and `g<group>` values.
pub(crate) fn describe(groups: &[(u32, String)], others: &[String], saved: &[(String, String)]) -> String {
    let value = |k: &str| saved.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
    let num = |k: &str| value(k).and_then(|v| v.parse::<f64>().ok());
    let name = |n: u32| groups.iter().find(|(g, _)| *g == n).map_or_else(|| format!("group {n}"), |(_, c)| format!("{c} (g{n})"));
    let here: Vec<String> = groups.iter().filter(|(n, _)| num(&format!("o{n}")).is_some_and(|v| v >= 0.5)).map(|(n, _)| name(*n)).collect();
    let last = num("last").filter(|v| *v >= 0.5).map(|v| name(v.round() as u32));
    let raw = |prefix: &str| groups.iter().map(|(n, _)| format!("{prefix}{n}={}", value(&format!("{prefix}{n}")).unwrap_or("-"))).collect::<Vec<_>>().join(" ");
    let others = if others.is_empty() { String::new() } else { format!("; without a mod to switch {}", others.join(", ")) };
    format!("on screen {}{others}; came on last {}; saved {} last={}; picks {}",
        if here.is_empty() { "nobody".to_string() } else { here.join(", ") },
        last.as_deref().unwrap_or("nobody"), raw("o"), value("last").unwrap_or("-"), raw("g"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_names_who_is_on_screen_and_the_values_behind_it() {
        let groups = vec![(3, "Ellen".to_string()), (5, "Lycaon".to_string()), (7, "Miyabi".to_string())];
        let saved: Vec<(String, String)> = [("o3", "1"), ("o5", "0.000000"), ("o7", "1.000000"), ("last", "7"), ("g3", "2"), ("asked", "4")]
            .into_iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        assert_eq!(describe(&groups, &["Belle".to_string()], &saved),
            "on screen Ellen (g3), Miyabi (g7); without a mod to switch Belle; came on last Miyabi (g7); saved o3=1 o5=0.000000 o7=1.000000 last=7; picks g3=2 g5=- g7=-");
        assert_eq!(describe(&groups, &[], &[]), "on screen nobody; came on last nobody; saved o3=- o5=- o7=- last=-; picks g3=- g5=- g7=-");
        // a group the app no longer has is still named by its number
        let saved = vec![("last".to_string(), "9".to_string())];
        assert!(describe(&groups, &[], &saved).contains("came on last group 9"));
    }
}
