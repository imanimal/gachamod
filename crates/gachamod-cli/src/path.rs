//! The program's folder on the user's PATH, so "gachamod-cli" works in every terminal: Settings' switch, setup and
//! `gachamod-cli path on|off`. Only the user's own PATH (HKCU\Environment) and only this one entry of it: the rest is
//! written back letter for letter, in the kind of value it was.
use std::path::Path;

fn same(entry: &str, dir: &str) -> bool {
    let plain = |s: &str| s.trim().trim_matches('"').trim_end_matches(['\\', '/']).replace('/', "\\").to_lowercase();
    plain(entry) == plain(dir)
}

pub fn has(path: &str, dir: &str) -> bool { path.split(';').any(|e| same(e, dir)) }

/// `path` with `dir` at its end, or None when it's there.
pub fn with(path: &str, dir: &str) -> Option<String> {
    if has(path, dir) { return None; }
    Some(if path.is_empty() || path.ends_with(';') { format!("{path}{dir}") } else { format!("{path};{dir}") })
}

/// `path` without `dir`, or None when it isn't there.
pub fn without(path: &str, dir: &str) -> Option<String> {
    has(path, dir).then(|| path.split(';').filter(|e| !same(e, dir)).collect::<Vec<_>>().join(";"))
}

#[cfg(windows)]
mod os {
    use super::*;
    use std::io;
    use winreg::enums::{RegType, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
    use winreg::{RegKey, RegValue};

    const KEY: &str = "Environment";
    const NAME: &str = "Path";
    /// Windows' own limit for one variable.
    const MOST: usize = 32_760;

    fn read(key: &RegKey) -> io::Result<Option<(String, RegType)>> {
        let v = match key.get_raw_value(NAME) { Ok(v) => v, Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None), Err(e) => return Err(e) };
        if !matches!(v.vtype, RegType::REG_SZ | RegType::REG_EXPAND_SZ) { return Err(io::Error::new(io::ErrorKind::InvalidData, "your PATH isn't saved as text")); }
        let wide: Vec<u16> = v.bytes.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
        let end = wide.iter().position(|c| *c == 0).unwrap_or(wide.len());
        // letters that don't survive being read can't be written back, so nothing is touched then
        let text = String::from_utf16(&wide[..end]).map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "your PATH has letters gachamod can't read"))?;
        Ok(Some((text, v.vtype)))
    }

    pub(super) fn set_in(root: &RegKey, key: &str, dir: &str, on: bool) -> io::Result<bool> {
        if dir.contains(';') { return Err(io::Error::new(io::ErrorKind::InvalidInput, "PATH can't hold a folder with ; in the name")); }
        let (key, _) = root.create_subkey_with_flags(key, KEY_READ | KEY_WRITE)?;
        let was = read(&key)?;
        let (text, kind) = was.unwrap_or((String::new(), RegType::REG_EXPAND_SZ));
        let Some(next) = (if on { with(&text, dir) } else { without(&text, dir) }) else { return Ok(false) };
        if next.len() > MOST { return Err(io::Error::new(io::ErrorKind::InvalidInput, "your PATH is too long to add to")); }
        if next.is_empty() { key.delete_value(NAME)?; return Ok(true); }
        let bytes = next.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
        key.set_raw_value(NAME, &RegValue { vtype: kind, bytes })?;
        Ok(true)
    }

    pub fn is_on(dir: &Path) -> bool {
        RegKey::predef(HKEY_CURRENT_USER).open_subkey(KEY).and_then(|k| read(&k)).ok().flatten().is_some_and(|(p, _)| has(&p, &dir.to_string_lossy()))
    }

    /// Put `dir` on PATH or take it off. True when that changed something. Programs that are open keep the old one.
    pub fn set(dir: &Path, on: bool) -> io::Result<bool> {
        let changed = set_in(&RegKey::predef(HKEY_CURRENT_USER), KEY, &dir.to_string_lossy(), on)?;
        if changed { tell(); }
        Ok(changed)
    }

    /// Explorer hands the new PATH to what it starts from now on.
    fn tell() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE};
        let what: Vec<u16> = "Environment\0".encode_utf16().collect();
        let mut answer = 0;
        unsafe { SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, what.as_ptr() as isize, SMTO_ABORTIFHUNG, 1000, &mut answer) };
    }
}

#[cfg(windows)]
pub use os::{is_on, set};
#[cfg(not(windows))]
pub fn is_on(_: &Path) -> bool { false }
#[cfg(not(windows))]
pub fn set(_: &Path, _: bool) -> std::io::Result<bool> { Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "gachamod only does this on Windows")) }

#[cfg(test)]
mod tests {
    use super::*;

    const DIR: &str = r"C:\Users\me\AppData\Local\gachamod";

    #[test]
    fn only_our_entry_comes_and_goes() {
        for was in ["", r"%USERPROFILE%\bin", r"C:\a;;C:\b", r"C:\a;", r#""C:\with ; odd";C:\b"#] {
            let on = with(was, DIR).unwrap();
            assert!(has(&on, DIR) && on.starts_with(was), "{on}");
            assert!(with(&on, DIR).is_none());
            assert_eq!(without(&on, DIR).unwrap().trim_end_matches(';'), was.trim_end_matches(';'));
        }
        assert!(without(r"C:\a;C:\Users\me\AppData\Local\gachamod2", DIR).is_none());
    }

    #[test]
    fn it_is_known_however_it_is_written() {
        for e in [r"c:\users\ME\appdata\local\gachamod\", r#""C:\Users\me\AppData\Local\gachamod""#, "C:/Users/me/AppData/Local/gachamod"] {
            assert!(has(&format!(r"C:\a;{e};C:\b"), DIR), "{e}");
            assert_eq!(without(&format!(r"C:\a;{e};C:\b"), DIR).unwrap(), r"C:\a;C:\b");
        }
    }

    /// In a key of its own that goes away after, never the real Environment.
    #[cfg(windows)]
    #[test]
    fn the_registry_keeps_the_kind_of_value() {
        use winreg::enums::*;
        let root = winreg::RegKey::predef(HKEY_CURRENT_USER);
        let key = format!(r"Software\gachamod-cli-test-{}", std::process::id());
        let (k, _) = root.create_subkey(&key).unwrap();
        for (kind, was) in [(RegType::REG_EXPAND_SZ, r"%USERPROFILE%\bin;D:\ツール"), (RegType::REG_SZ, r"C:\a")] {
            let bytes = was.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
            k.set_raw_value("Path", &winreg::RegValue { vtype: kind.clone(), bytes }).unwrap();
            assert!(os::set_in(&root, &key, DIR, true).unwrap() && !os::set_in(&root, &key, DIR, true).unwrap());
            assert_eq!(k.get_value::<String, _>("Path").unwrap(), format!("{was};{DIR}"));
            assert!(os::set_in(&root, &key, DIR, false).unwrap() && !os::set_in(&root, &key, DIR, false).unwrap());
            assert_eq!(k.get_value::<String, _>("Path").unwrap(), was);
            assert_eq!(k.get_raw_value("Path").unwrap().vtype, kind);
        }
        k.delete_value("Path").unwrap();
        assert!(os::set_in(&root, &key, DIR, true).unwrap() && os::set_in(&root, &key, DIR, false).unwrap());
        assert!(k.get_raw_value("Path").is_err(), "a PATH that was only ours goes away again");
        assert!(os::set_in(&root, &key, r"C:\odd;name", true).is_err());
        root.delete_subkey_all(&key).unwrap();
    }
}
