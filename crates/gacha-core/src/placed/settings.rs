//! Settings files of a game that mods change: Wuthering Waves' `Engine.ini` and the like. A mod ships the whole file as its author
//! had it, with the lines that every copy has. Put over the player's file it would take their own settings along, and XXMI's, which
//! writes a few lines in there too. So only the mod's lines go in, and come out again one by one (out.rs `without`).
use super::out::{self, Line, Settings};

/// The game's settings files mods come for, and the folder they lie in. Silver Palace drops lines it doesn't know when it closes, and they go
/// back in then (placed.rs), so the file needn't be locked, which would also keep the player's own changes out of it.
pub(crate) const FILES: &[&str] = &["engine.ini", "deviceprofiles.ini", "input.ini", "scalability.ini"];
pub(crate) fn folder(game: &str) -> Option<&'static str> {
    match game { "ww" => Some("Client/Saved/Config/WindowsNoEditor"), "sp" => Some("SilverPalace/Saved/Config/WindowsClient"), _ => None }
}

/// What makes two lines of one section the same setting: the name before "=", and for a line that a section can hold many of
/// ("CVars=r.X=1", "+Suppress=Y") what it sets as well.
fn setting(line: &str, many: bool) -> Option<String> {
    let l = line.trim();
    if l.is_empty() || l.starts_with([';', '#']) { return None; }
    let (k, v) = l.split_once('=')?;
    let k = k.trim().to_lowercase();
    if !many && !k.starts_with(['+', '-', '.', '!']) { return Some(k); }
    let v = v.trim().to_lowercase();
    Some(format!("{k}={}", if k.ends_with("cvars") { v.split_once('=').map_or(v.as_str(), |(n, _)| n.trim()) } else { &v }))
}

/// The settings in a mod's file by section. Where the game looks for its own files isn't a mod's to say: those lines are of the game
/// version the author had, and a wrong one stops the game from starting.
fn sections(text: &str) -> Vec<(String, Vec<(String, String)>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for l in text.lines().map(str::trim) {
        if let Some(name) = l.strip_prefix('[').and_then(|l| l.strip_suffix(']')) { out.push((name.into(), Vec::new())); }
        else if let Some((_, v)) = out.last_mut() { v.push(l.into()); }
    }
    out.retain(|(n, _)| !n.eq_ignore_ascii_case("Core.System"));
    out.into_iter().map(|(n, lines)| {
        let count = |k: &str| lines.iter().filter(|l| setting(l, false).as_deref() == Some(k)).count();
        let mut v: Vec<(String, String)> = Vec::new();
        for l in &lines {
            let Some(k) = setting(l, false) else { continue };
            let id = if count(&k) > 1 || k == "cvars" { setting(l, true).unwrap_or(k) } else { k };
            // of two lines for one setting the game takes the later one
            v.retain(|(i, _)| *i != id);
            v.push((id, l.clone()));
        }
        (n, v)
    }).filter(|(_, v)| !v.is_empty()).collect()
}

/// Whether a file with this text has a setting to put in.
pub(crate) fn has_any(text: &str) -> bool { !sections(text).is_empty() }

/// `text` with the lines of these mods in it, the later one's over the earlier one's, and what that changed.
pub(crate) fn with(text: &str, mods: &[String]) -> (String, Settings) {
    let (mut lines, nl) = out::split(text);
    let mut s = Settings::default();
    for (name, settings) in mods.iter().flat_map(|m| sections(m)) {
        if out::within(&lines, &name).is_none() {
            if lines.last().is_some_and(|l| !l.trim().is_empty()) { lines.push(String::new()); }
            lines.push(format!("[{name}]"));
            s.sections.push(name.clone());
        }
        for (id, ours) in settings {
            let Some((from, to)) = out::within(&lines, &name) else { continue };
            let many = id.contains('=') || id.starts_with(['+', '-', '.', '!']);
            let there = (from..to).rev().find(|&i| setting(&lines[i], many).as_deref() == Some(id.as_str()));
            match there {
                Some(i) if lines[i].trim() == ours => {}
                Some(i) => { let was = std::mem::replace(&mut lines[i], ours.clone()); s.lines.push(Line { section: name.clone(), ours, was: Some(was) }); }
                None => {
                    // under the last line of the section, above the empty ones that end it
                    let end = (from..to).rev().find(|&i| !lines[i].trim().is_empty()).map_or(from, |i| i + 1);
                    lines.insert(end, ours.clone());
                    s.lines.push(Line { section: name.clone(), ours, was: None });
                }
            }
        }
    }
    (out::join(&lines, nl), s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mods_lines_go_in_and_come_out() {
        let own = "[Core.System]\r\nPaths=../../../Engine/Content\r\n\r\n[SystemSettings]\r\nr.Mine=1\r\nr.ViewDistanceScale=1\r\n\r\n[Other]\r\na=1\r\n";
        let a = "[Core.System]\nPaths=../../../Old/Content\n\n[SystemSettings]\n; a comment\nr.ViewDistanceScale=5\nr.Shadow = 0\n\n[/Script/Engine.RendererSettings]\nr.X=1\n".to_string();
        let b = "[Windows_High DeviceProfile]\nCVars=r.Pool=0\nCVars=r.Boost=20\n[SystemSettings]\nr.ViewDistanceScale=7\n".to_string();
        let (text, s) = with(own, &[a.clone(), b.clone()]);
        assert_eq!(text, "[Core.System]\r\nPaths=../../../Engine/Content\r\n\r\n[SystemSettings]\r\nr.Mine=1\r\nr.ViewDistanceScale=7\r\nr.Shadow = 0\r\n\r\n[Other]\r\na=1\r\n\r\n[/Script/Engine.RendererSettings]\r\nr.X=1\r\n\r\n[Windows_High DeviceProfile]\r\nCVars=r.Pool=0\r\nCVars=r.Boost=20\r\n");
        assert_eq!(out::without(&text, &s), own);
        // what the player or the game changed since stays, and so does a line that came to one of our sections
        let theirs = text.replace("r.ViewDistanceScale=7", "r.ViewDistanceScale=2").replace("r.Mine=1", "r.Mine=3").replace("r.X=1", "r.X=1\r\nr.New=1");
        assert_eq!(out::without(&theirs, &s), own.replace("r.ViewDistanceScale=1", "r.ViewDistanceScale=2").replace("r.Mine=1", "r.Mine=3") + "\r\n[/Script/Engine.RendererSettings]\r\nr.New=1\r\n");
        // an empty file, and lines that are there already
        let (text, s) = with("", std::slice::from_ref(&b));
        assert!(text.starts_with("[Windows_High DeviceProfile]\r\n") && out::without(&text, &s).trim().is_empty());
        assert_eq!(with(&text, &[b]), (text.clone(), Settings::default()));
        assert!(!has_any("[Core.System]\nPaths=x\n") && has_any(&a));
    }

    #[test]
    fn utf16_stays_utf16() {
        let b = out::bytes_of("[A]\r\nname=鳴潮\r\n", true);
        assert_eq!(out::text_of(&b), ("[A]\r\nname=鳴潮\r\n".into(), true));
        assert_eq!(out::text_of("\u{feff}[A]".as_bytes()), ("[A]".into(), false));
    }
}
