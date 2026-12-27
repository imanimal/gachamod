//! Linux's side of platform.rs: the `gachamod:` link handler and opening `.gmod` files, the freedesktop way. A
//! desktop entry (`~/.local/share/applications/gachamod.desktop`) names the program and what it opens, a line in
//! `~/.config/mimeapps.list` makes it the default for each, and a small MIME file says `.gmod` and `.gachamod` are
//! gachamod packs. Everything is per user. The entry also puts gachamod in the desktop's app menu, which an AppImage
//! doesn't get by itself. Owner: SYSTEM.
//!
//! Built on every system (it only reads and writes text files), so its tests run on Windows too.
use super::{Integration, FILE_ID, SCHEME_ID};
use crate::error::{Error, Result};
use std::fs;
use std::path::{Path, PathBuf};

pub const DESKTOP: &str = "gachamod.desktop";
const SCHEME_MIME: &str = "x-scheme-handler/gachamod";
const PACK_MIME: &str = "application/x-gachamod";
const SECTION: &str = "[Default Applications]";
const ICON: &[u8] = include_bytes!("../../../../src-tauri/icons/128x128.png");

fn mime_of(id: &str) -> Result<&'static str> {
    match id {
        SCHEME_ID => Ok(SCHEME_MIME),
        FILE_ID => Ok(PACK_MIME),
        other => Err(Error::Invalid(format!("Unknown integration \"{other}\""))),
    }
}

/// The user's data and config folders (`$XDG_DATA_HOME` or `~/.local/share`, `$XDG_CONFIG_HOME` or `~/.config`).
pub fn homes() -> Option<(PathBuf, PathBuf)> {
    let home = std::env::var_os("HOME").filter(|h| !h.is_empty()).map(PathBuf::from)?;
    let dir = |var: &str, rel: &str| std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| home.join(rel));
    Some((dir("XDG_DATA_HOME", ".local/share"), dir("XDG_CONFIG_HOME", ".config")))
}

/// The file a link should start. An AppImage runs from a mount that is gone once it closes, so there it is the
/// AppImage file itself (`$APPIMAGE`), not the exe inside.
pub fn program(exe: &Path) -> PathBuf {
    std::env::var_os("APPIMAGE").filter(|a| !a.is_empty()).map(PathBuf::from).unwrap_or_else(|| exe.to_path_buf())
}

/// The desktop entry for `program`, opening `mimes`.
pub fn entry(program: &Path, mimes: &[&str]) -> String {
    // inside the quotes these four mean something to the desktop's launcher
    let quoted: String = program.to_string_lossy().chars().flat_map(|c| if "\"`$\\".contains(c) { vec!['\\', c] } else { vec![c] }).collect();
    let list: String = mimes.iter().map(|m| format!("{m};")).collect();
    format!("[Desktop Entry]\nType=Application\nName=gachamod\nComment=Mod manager for 3DMigoto model importer games\nExec=\"{quoted}\" %u\nIcon=gachamod\nTerminal=false\nCategories=Game;Utility;\nStartupWMClass=gachamod\nMimeType={list}\n")
}

fn value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().find_map(|l| l.trim().strip_prefix(key).and_then(|r| r.trim_start().strip_prefix('=')).map(str::trim))
}

/// The program a desktop entry starts.
pub fn exec_in(text: &str) -> Option<String> {
    let exec = value(text, "Exec")?;
    let Some(rest) = exec.strip_prefix('"') else { return exec.split_whitespace().next().map(String::from) };
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.extend(chars.next()),
            '"' => break,
            o => out.push(o),
        }
    }
    Some(out).filter(|s| !s.is_empty())
}

/// What a desktop entry says it opens.
pub fn mimes_in(text: &str) -> Vec<String> {
    value(text, "MimeType").map(|v| v.split(';').map(str::trim).filter(|m| !m.is_empty()).map(String::from).collect()).unwrap_or_default()
}

/// The default app for `mime` in a mimeapps.list.
pub fn default_of(list: &str, mime: &str) -> Option<String> {
    let mut inside = false;
    for line in list.lines().map(str::trim) {
        if line.starts_with('[') { inside = line == SECTION; continue; }
        if !inside { continue; }
        let Some((k, v)) = line.split_once('=') else { continue };
        if k.trim() == mime { return v.split(';').map(str::trim).find(|a| !a.is_empty()).map(String::from); }
    }
    None
}

/// A mimeapps.list with `app` as the default for `mime` (None: no default), every other line kept.
pub fn with_default(list: &str, mime: &str, app: Option<&str>) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut inside = false;
    let mut placed = false;
    for line in list.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            inside = t == SECTION;
            out.push(line.to_string());
            if inside && !placed { if let Some(a) = app { out.push(format!("{mime}={a}")); } placed = true; }
            continue;
        }
        if inside && t.split_once('=').is_some_and(|(k, _)| k.trim() == mime) { continue; }
        out.push(line.to_string());
    }
    if !placed {
        if let Some(a) = app {
            if out.last().is_some_and(|l| !l.trim().is_empty()) { out.push(String::new()); }
            out.push(SECTION.to_string());
            out.push(format!("{mime}={a}"));
        }
    }
    let mut text = out.join("\n");
    if !text.is_empty() { text.push('\n'); }
    text
}

fn is_gachamod(target: &str) -> bool {
    Path::new(target).file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().contains("gachamod"))
}

pub fn status(data: &Path, config: &Path, program: &Path) -> Vec<Integration> {
    let entry = fs::read_to_string(data.join("applications").join(DESKTOP)).unwrap_or_default();
    let ours_file = exec_in(&entry).is_some_and(|e| Path::new(&e) == program);
    let listed = mimes_in(&entry);
    let apps = fs::read_to_string(config.join("mimeapps.list")).unwrap_or_default();
    let one = |id: &str, label: &str, mime: &str| {
        let default = default_of(&apps, mime);
        let ours = ours_file && listed.iter().any(|m| m == mime) && default.as_deref().map_or(true, |d| d == DESKTOP);
        // another copy of gachamod counts as free, so the copy opened last handles links and files
        let owner = default.filter(|d| d != DESKTOP && !d.to_lowercase().contains("gachamod")).map(|d| d.trim_end_matches(".desktop").to_string());
        Integration { id: id.into(), label: label.into(), supported: true, ours, owner }
    };
    vec![one(SCHEME_ID, "1-click installs from GameBanana", SCHEME_MIME), one(FILE_ID, "Open .gmod files", PACK_MIME)]
}

fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(dir) = path.parent() { fs::create_dir_all(dir)?; }
    crate::xxmi::write_atomic(path, bytes)
}

/// The desktop's caches of entries and file types. Neither tool has to be there: the files themselves are enough
/// for most desktops, which read them when they change.
fn refresh(data: &Path) {
    for (tool, dir) in [("update-desktop-database", data.join("applications")), ("update-mime-database", data.join("mime"))] {
        let _ = std::process::Command::new(tool).arg(&dir).stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
    }
}

/// The entry's file types after a change: the ones a gachamod entry lists already, with `mime` added or taken out.
fn mimes_after(data: &Path, mime: &str, on: bool) -> Vec<String> {
    let old = fs::read_to_string(data.join("applications").join(DESKTOP)).unwrap_or_default();
    let mut mimes: Vec<String> = if exec_in(&old).is_some_and(|e| is_gachamod(&e)) { mimes_in(&old) } else { Vec::new() };
    mimes.retain(|m| m != mime);
    if on { mimes.push(mime.to_string()); }
    mimes
}

fn set_default(config: &Path, mime: &str, app: Option<&str>) -> Result<()> {
    let path = config.join("mimeapps.list");
    // every app's choices are in this file: one that can't be read is left alone
    let old = match fs::read_to_string(&path) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()), t => t.unwrap_or_default() };
    let new = with_default(&old, mime, app);
    if new != old { write(&path, new.as_bytes())?; }
    Ok(())
}

/// Point one integration at `program`, taking it from another app.
pub fn register(data: &Path, config: &Path, program: &Path, id: &str) -> Result<()> {
    let mime = mime_of(id)?;
    let mimes = mimes_after(data, mime, true);
    write(&data.join("applications").join(DESKTOP), entry(program, &mimes.iter().map(String::as_str).collect::<Vec<_>>()).as_bytes())?;
    write(&data.join("icons/hicolor/128x128/apps/gachamod.png"), ICON)?;
    if id == FILE_ID {
        write(&data.join("mime/packages/gachamod.xml"), b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<mime-info xmlns=\"http://www.freedesktop.org/standards/shared-mime-info\">\n  <mime-type type=\"application/x-gachamod\">\n    <comment>gachamod mod pack</comment>\n    <glob pattern=\"*.gmod\"/>\n    <glob pattern=\"*.gachamod\"/>\n  </mime-type>\n</mime-info>\n")?;
    }
    set_default(config, mime, Some(DESKTOP))?;
    refresh(data);
    Ok(())
}

/// Remove gachamod's hold on one integration. A default that names another app is left alone.
pub fn unregister(data: &Path, config: &Path, program: &Path, id: &str) -> Result<()> {
    let mime = mime_of(id)?;
    let mimes = mimes_after(data, mime, false);
    let file = data.join("applications").join(DESKTOP);
    if mimes.is_empty() {
        match fs::remove_file(&file) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()), _ => {} }
    } else {
        write(&file, entry(program, &mimes.iter().map(String::as_str).collect::<Vec<_>>()).as_bytes())?;
    }
    if id == FILE_ID { let _ = fs::remove_file(data.join("mime/packages/gachamod.xml")); }
    let apps = fs::read_to_string(config.join("mimeapps.list")).unwrap_or_default();
    if default_of(&apps, mime).as_deref() == Some(DESKTOP) { set_default(config, mime, None)?; }
    refresh(data);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_and_reads_a_desktop_entry() {
        let text = entry(Path::new("/home/a/Apps/gacha mod$1.AppImage"), &[SCHEME_MIME, PACK_MIME]);
        assert!(text.contains("Exec=\"/home/a/Apps/gacha mod\\$1.AppImage\" %u\n"));
        assert!(text.contains("MimeType=x-scheme-handler/gachamod;application/x-gachamod;\n"));
        assert_eq!(exec_in(&text).as_deref(), Some("/home/a/Apps/gacha mod$1.AppImage"));
        assert_eq!(mimes_in(&text), [SCHEME_MIME, PACK_MIME]);
        assert_eq!(exec_in("Exec=/usr/bin/other %f\n").as_deref(), Some("/usr/bin/other"));
        assert_eq!(exec_in("Name=x\n"), None);
    }

    #[test]
    fn sets_a_default_and_keeps_the_rest() {
        let old = "[Added Associations]\ntext/plain=kate.desktop;\n\n[Default Applications]\ntext/html=firefox.desktop\nx-scheme-handler/gachamod=other.desktop;\n";
        assert_eq!(default_of(old, SCHEME_MIME).as_deref(), Some("other.desktop"));
        let new = with_default(old, SCHEME_MIME, Some(DESKTOP));
        assert_eq!(new, "[Added Associations]\ntext/plain=kate.desktop;\n\n[Default Applications]\nx-scheme-handler/gachamod=gachamod.desktop\ntext/html=firefox.desktop\n");
        assert_eq!(default_of(&new, "text/html").as_deref(), Some("firefox.desktop"));
        assert_eq!(with_default(&new, SCHEME_MIME, None), "[Added Associations]\ntext/plain=kate.desktop;\n\n[Default Applications]\ntext/html=firefox.desktop\n");
        // no file yet, and one without the section
        assert_eq!(with_default("", PACK_MIME, Some(DESKTOP)), "[Default Applications]\napplication/x-gachamod=gachamod.desktop\n");
        assert_eq!(with_default("[Added Associations]\na/b=c.desktop\n", PACK_MIME, Some(DESKTOP)), "[Added Associations]\na/b=c.desktop\n\n[Default Applications]\napplication/x-gachamod=gachamod.desktop\n");
        assert_eq!(with_default("", PACK_MIME, None), "");
    }

    #[test]
    fn registers_takes_over_and_lets_go() {
        let tmp = tempfile::tempdir().unwrap();
        let (data, config) = (tmp.path().join("share"), tmp.path().join("config"));
        let me = tmp.path().join("gachamod.AppImage");
        let free = status(&data, &config, &me);
        assert!(free.iter().all(|i| i.supported && !i.ours && i.owner.is_none()));

        // another app holds the links
        fs::create_dir_all(&config).unwrap();
        fs::write(config.join("mimeapps.list"), "[Default Applications]\nx-scheme-handler/gachamod=modder.desktop\n").unwrap();
        assert_eq!(status(&data, &config, &me)[0].owner.as_deref(), Some("modder"));

        register(&data, &config, &me, SCHEME_ID).unwrap();
        register(&data, &config, &me, FILE_ID).unwrap();
        let st = status(&data, &config, &me);
        assert!(st.iter().all(|i| i.ours && i.owner.is_none()), "{st:?}");
        assert!(data.join("mime/packages/gachamod.xml").is_file() && data.join("icons/hicolor/128x128/apps/gachamod.png").is_file());

        // the AppImage moved: this copy doesn't hold them anymore, and nothing else does
        let moved = tmp.path().join("Apps").join("gachamod.AppImage");
        assert!(status(&data, &config, &moved).iter().all(|i| !i.ours && i.owner.is_none()));

        unregister(&data, &config, &me, SCHEME_ID).unwrap();
        let st = status(&data, &config, &me);
        assert!(!st[0].ours && st[1].ours);
        unregister(&data, &config, &me, FILE_ID).unwrap();
        assert!(!data.join("applications").join(DESKTOP).exists());
        assert_eq!(fs::read_to_string(config.join("mimeapps.list")).unwrap(), "[Default Applications]\n");
        assert!(register(&data, &config, &me, "file:other").is_err());
    }
}
