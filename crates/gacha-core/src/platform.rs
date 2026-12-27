//! Windows hooks, all per user under HKCU\Software\Classes (no admin): the `gachamod:` link handler and opening
//! `.gmod` files (and `.gachamod`, their name before) with the app. Owner: SYSTEM area (docs/spec.md, "Links and files").
//! On Linux the same two are a desktop entry and a default in mimeapps.list (platform/xdg.rs).
//!
//! GameBanana's 1-click buttons call a manager's own scheme, so `gachamod:` is the one to hold.

use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Integration {
    /// "scheme:gachamod", "file:.gachamod" (the id stays from before the rename, as saved settings use it)
    pub id: String,
    pub label: String,
    pub supported: bool,
    /// Points at this app.
    pub ours: bool,
    /// Another program's name when it holds it.
    pub owner: Option<String>,
}

pub const SCHEME_ID: &str = "scheme:gachamod";
pub const FILE_ID: &str = "file:.gachamod";
#[cfg_attr(not(windows), allow(dead_code))]
const PROG_ID: &str = "gachamod.pack";
/// The pack extensions the file id covers: the current one first, which decides the status.
#[cfg_attr(not(windows), allow(dead_code))]
const PACK_EXTS: [&str; 2] = [".gmod", ".gachamod"];
#[cfg_attr(not(windows), allow(dead_code))]
const CLASSES: &str = r"Software\Classes";

/// The exe path in a shell open command like `"C:\Apps\gachamod.exe" "%1"`.
pub fn command_exe(cmd: &str) -> Option<String> {
    let c = cmd.trim();
    if let Some(rest) = c.strip_prefix('"') { return rest.split('"').next().map(String::from).filter(|s| !s.is_empty()); }
    let lower = c.to_lowercase();
    lower.find(".exe").map(|i| c[..i + 4].to_string())
}

/// The setting that remembers a user turned one off ("0"), so a start never turns it back on.
pub fn setting_key(id: &str) -> String { format!("integration.{id}") }

/// The ids the user turned off in Settings.
pub fn turned_off(db: &crate::db::Db) -> Vec<&'static str> {
    [SCHEME_ID, FILE_ID].into_iter().filter(|id| db.setting(&setting_key(id)).ok().flatten().as_deref() == Some("0")).collect()
}

/// An exe path or name that is a copy of gachamod (installed, portable, moved or a dev build).
fn is_gachamod(target: &str) -> bool {
    Path::new(target).file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().contains("gachamod"))
}

/// Who holds a command: None when it points at `exe` or at nothing, else the holder's file name. Another copy of
/// gachamod counts as free, so the copy opened last handles links and files.
pub fn holder(cmd: Option<&str>, exe: &Path) -> (bool, Option<String>) {
    let Some(target) = cmd.and_then(command_exe) else { return (false, None) };
    let ours = Path::new(&target).to_string_lossy().eq_ignore_ascii_case(&exe.to_string_lossy());
    if ours { return (true, None); }
    if is_gachamod(&target) { return (false, None); }
    let name = Path::new(&target).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(target.clone());
    (false, Some(name))
}

#[cfg_attr(windows, allow(dead_code))]
mod xdg;

#[cfg(windows)]
mod reg {
    use super::*;
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};

    fn read(root: &RegKey, path: &str) -> Option<String> {
        root.open_subkey(path).ok()?.get_value::<String, _>("").ok().filter(|s| !s.is_empty())
    }

    pub fn status(root: &RegKey, base: &str, exe: &Path) -> Vec<Integration> {
        let scheme_cmd = read(root, &format!(r"{base}\gachamod\shell\open\command"));
        let (s_ours, s_owner) = holder(scheme_cmd.as_deref(), exe);
        let prog = read(root, &format!(r"{base}\{}", PACK_EXTS[0])).unwrap_or_else(|| PROG_ID.into());
        let file_cmd = read(root, &format!(r"{base}\{prog}\shell\open\command"));
        let (mut f_ours, mut f_owner) = holder(file_cmd.as_deref(), exe);
        // Explorer's own choice wins over the class when the user picked another app with "Open with"
        if let Ok(k) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\{}\UserChoice", PACK_EXTS[0])) {
            if let Ok(choice) = k.get_value::<String, _>("ProgId") {
                let gachamod = choice.to_lowercase().contains("gachamod");
                if !choice.eq_ignore_ascii_case(&prog) && !gachamod { f_ours = false; f_owner = Some(choice); }
            }
        }
        vec![
            Integration { id: SCHEME_ID.into(), label: "1-click installs from GameBanana".into(), supported: true, ours: s_ours, owner: s_owner },
            Integration { id: FILE_ID.into(), label: "Open .gmod files".into(), supported: true, ours: f_ours, owner: f_owner },
        ]
    }

    fn set(root: &RegKey, path: &str, name: &str, value: &str) -> Result<()> {
        let (k, _) = root.create_subkey(path)?;
        k.set_value(name, &value.to_string())?;
        Ok(())
    }

    pub fn register(root: &RegKey, base: &str, exe: &Path, id: &str) -> Result<()> {
        let exe = exe.to_string_lossy();
        let open = format!("\"{exe}\" \"%1\"");
        let icon = format!("\"{exe}\",0");
        match id {
            SCHEME_ID => {
                set(root, &format!(r"{base}\gachamod"), "", "URL:gachamod")?;
                set(root, &format!(r"{base}\gachamod"), "URL Protocol", "")?;
                set(root, &format!(r"{base}\gachamod\DefaultIcon"), "", &icon)?;
                set(root, &format!(r"{base}\gachamod\shell\open\command"), "", &open)?;
            }
            FILE_ID => {
                for ext in PACK_EXTS { set(root, &format!(r"{base}\{ext}"), "", PROG_ID)?; }
                set(root, &format!(r"{base}\{PROG_ID}"), "", "gachamod mod pack")?;
                set(root, &format!(r"{base}\{PROG_ID}\DefaultIcon"), "", &icon)?;
                set(root, &format!(r"{base}\{PROG_ID}\shell\open\command"), "", &open)?;
            }
            other => return Err(Error::Invalid(format!("Unknown integration \"{other}\""))),
        }
        Ok(())
    }

    fn points_at_gachamod(root: &RegKey, class: &str) -> bool {
        read(root, &format!(r"{class}\shell\open\command")).as_deref().and_then(command_exe).is_some_and(|e| is_gachamod(&e))
    }

    fn delete_tree(root: &RegKey, path: &str) -> Result<()> {
        match root.delete_subkey_all(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }

    /// Remove gachamod's entry. One that another program holds is left alone.
    pub fn unregister(root: &RegKey, base: &str, id: &str) -> Result<()> {
        match id {
            SCHEME_ID => {
                let class = format!(r"{base}\gachamod");
                if points_at_gachamod(root, &class) { delete_tree(root, &class)?; }
            }
            FILE_ID => {
                for e in PACK_EXTS {
                    let ext = format!(r"{base}\{e}");
                    // the class may be ours or the installer's ("gachamod pack"); both extensions point at the same one
                    let Some(prog) = read(root, &ext) else { continue };
                    let class = format!(r"{base}\{prog}");
                    let ours = points_at_gachamod(root, &class);
                    if ours { delete_tree(root, &class)?; }
                    if ours || prog == PROG_ID { root.open_subkey_with_flags(&ext, winreg::enums::KEY_SET_VALUE)?.delete_value("")?; }
                }
            }
            other => return Err(Error::Invalid(format!("Unknown integration \"{other}\""))),
        }
        Ok(())
    }

    pub fn hkcu() -> RegKey { RegKey::predef(HKEY_CURRENT_USER) }

    pub fn notify_shell() {
        use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
        // SAFETY: the documented call to refresh file associations; no pointers are passed.
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, std::ptr::null(), std::ptr::null()) };
    }
}

pub fn integrations(exe: &Path) -> Result<Vec<Integration>> {
    #[cfg(windows)]
    { Ok(reg::status(&reg::hkcu(), CLASSES, exe)) }
    #[cfg(not(windows))]
    {
        let Some((data, config)) = xdg::homes() else { return Ok(vec![]) };
        Ok(xdg::status(&data, &config, &xdg::program(exe)))
    }
}

/// Turn one integration (by id) on or off. On points it at this exe, taking it from another program; off removes
/// gachamod's entry. The caller saves the choice under `setting_key(id)`.
pub fn set(exe: &Path, id: &str, on: bool) -> Result<Vec<Integration>> {
    crate::sandbox::refuse(crate::sandbox::NO_LINKS)?;
    #[cfg(windows)]
    {
        let root = reg::hkcu();
        if on { reg::register(&root, CLASSES, exe, id)? } else { reg::unregister(&root, CLASSES, id)? }
        reg::notify_shell();
        integrations(exe)
    }
    #[cfg(not(windows))]
    {
        let (data, config) = xdg::homes().ok_or_else(|| Error::Invalid("Linux didn't say where the home folder is".into()))?;
        let program = xdg::program(exe);
        if on { xdg::register(&data, &config, &program, id)? } else { xdg::unregister(&data, &config, &program, id)? }
        integrations(exe)
    }
}

/// Register everything that is free or held by another copy of gachamod, except what the user turned off.
/// Called on every start; never takes one from another program.
pub fn register_free(exe: &Path, off: &[&str]) -> Result<()> {
    // a sandbox copy (sandbox.rs) leaves the PC's file associations to the real one
    if crate::sandbox::on() { return Ok(()); }
    #[cfg(windows)]
    {
        let root = reg::hkcu();
        let mut any = false;
        for i in reg::status(&root, CLASSES, exe) {
            if !i.ours && i.owner.is_none() && !off.contains(&i.id.as_str()) { reg::register(&root, CLASSES, exe, &i.id)?; any = true; }
        }
        if any { reg::notify_shell(); }
    }
    #[cfg(not(windows))]
    if let Some((data, config)) = xdg::homes() {
        let program = xdg::program(exe);
        for i in xdg::status(&data, &config, &program) {
            if !i.ours && i.owner.is_none() && !off.contains(&i.id.as_str()) { xdg::register(&data, &config, &program, &i.id)?; }
        }
    }
    Ok(())
}

// ── names ──

/// A file or folder name short enough for this system. Windows counts characters, and the callers cut to its limit
/// already. Linux counts bytes, 255 of them, and a Chinese character is three: the name is cut to 200 bytes there,
/// which leaves room for "DISABLED " in front and " (2)" behind.
pub fn fit_name(name: &str) -> &str {
    if cfg!(windows) || name.len() <= 200 { return name; }
    let mut end = 200;
    while !name.is_char_boundary(end) { end -= 1; }
    &name[..end]
}

// ── safe moves and free space ──

/// Rename `from` to `to`, never replacing anything at `to`. Windows' `fs::rename` silently overwrites a file there,
/// so this asks for a plain move and fails with `AlreadyExists` when the name is taken. A move to another drive fails
/// with Windows error 17, like `fs::rename`.
pub fn rename_new(from: &Path, to: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    { fsx::move_plain(from, to) }
    #[cfg(not(windows))]
    {
        if std::fs::symlink_metadata(to).is_ok() { return Err(std::io::ErrorKind::AlreadyExists.into()); }
        std::fs::rename(from, to)
    }
}

/// Copy a file and have the drive write it through, for a move that deletes the original next: after a power cut the copy
/// would otherwise be a file of zeros with nothing left to copy again.
pub fn copy_through(from: &Path, to: &Path) -> std::io::Result<u64> {
    let n = std::fs::copy(from, to)?;
    let was = std::fs::metadata(to)?.permissions();
    // a read-only file can't be flushed as one
    #[cfg(windows)]
    if was.readonly() {
        let mut open = was.clone();
        #[allow(clippy::permissions_set_readonly_false)]
        open.set_readonly(false);
        std::fs::set_permissions(to, open)?;
    }
    #[cfg(windows)]
    let f = std::fs::OpenOptions::new().write(true).open(to)?;
    #[cfg(not(windows))]
    let f = std::fs::File::open(to)?;
    f.sync_all()?;
    if was.readonly() { std::fs::set_permissions(to, was)?; }
    Ok(n)
}

/// Have the drive write a folder's own entries through (a rename in it). Some drives can't, which leaves it to them.
pub fn flush_dir(dir: &Path) {
    let mut o = std::fs::OpenOptions::new();
    #[cfg(windows)]
    // FILE_FLAG_BACKUP_SEMANTICS opens a folder
    std::os::windows::fs::OpenOptionsExt::custom_flags(o.write(true), 0x0200_0000);
    #[cfg(not(windows))]
    o.read(true);
    let _ = o.open(dir).and_then(|f| f.sync_all());
}

/// Free bytes on the drive that holds `path`, or would hold it (the nearest folder that exists is asked). None when
/// Windows can't say.
pub fn free_space(path: &Path) -> Option<u64> {
    #[cfg(windows)]
    { fsx::free(path) }
    #[cfg(not(windows))]
    { let _ = path; None }
}

/// The roots of the disks built into this PC: no network drive, no stick or card, and nothing a program only shows as a
/// drive (Google Drive).
pub fn disks() -> Vec<std::path::PathBuf> {
    #[cfg(windows)]
    { fsx::disks() }
    #[cfg(not(windows))]
    { Vec::new() }
}

/// Kept free on top of what a job writes, so Windows and the game still have room.
pub const SPARE_BYTES: u64 = 256 << 20;

/// What `ensure_room` says when there isn't room.
pub const NO_ROOM: &str = "There isn't enough free space on the drive. Free some space, then try again";

/// Fails when writing `need` bytes under `path` would leave less than `SPARE_BYTES` free. Passes when the free space
/// can't be read.
pub fn ensure_room(path: &Path, need: u64) -> Result<()> {
    match free_space(path) {
        Some(free) if free < need.saturating_add(SPARE_BYTES) => Err(Error::Detailed {
            kind: "io",
            message: NO_ROOM.into(),
            detail: format!("needs {}, {} free", crate::install::size_text(need), crate::install::size_text(free)),
        }),
        _ => Ok(()),
    }
}

#[cfg(windows)]
mod fsx {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    #[link(name = "kernel32")]
    extern "system" {
        fn MoveFileExW(existing: *const u16, new: *const u16, flags: u32) -> i32;
        fn GetDiskFreeSpaceExW(dir: *const u16, free_to_caller: *mut u64, total: *mut u64, total_free: *mut u64) -> i32;
        fn GetLogicalDrives() -> u32;
        fn GetDriveTypeW(root: *const u16) -> u32;
        fn QueryDosDeviceW(name: *const u16, out: *mut u16, len: u32) -> u32;
    }

    /// A NUL-terminated wide path. Long ones get the `\\?\` prefix, the way std does it, so deep mod folders work.
    fn wide(p: &Path) -> std::io::Result<Vec<u16>> {
        let raw: Vec<u16> = p.as_os_str().encode_wide().collect();
        let mut out = if raw.len() < 248 { raw } else {
            let abs: Vec<u16> = std::path::absolute(p)?.as_os_str().encode_wide().collect();
            let has = |pre: &str| abs.starts_with(&pre.encode_utf16().collect::<Vec<_>>());
            if has(r"\\?\") || has(r"\\.\") { abs }
            else if has(r"\\") { r"\\?\UNC\".encode_utf16().chain(abs[2..].iter().copied()).collect() }
            else { r"\\?\".encode_utf16().chain(abs).collect() }
        };
        if out.contains(&0) { return Err(std::io::ErrorKind::InvalidInput.into()); }
        out.push(0);
        Ok(out)
    }

    /// MoveFileExW with no flags: no replacing, no copying across drives.
    pub fn move_plain(from: &Path, to: &Path) -> std::io::Result<()> {
        let (a, b) = (wide(from)?, wide(to)?);
        // SAFETY: both are NUL-terminated wide strings that outlive the call
        if unsafe { MoveFileExW(a.as_ptr(), b.as_ptr(), 0) } != 0 { return Ok(()); }
        Err(std::io::Error::last_os_error())
    }

    pub fn disks() -> Vec<std::path::PathBuf> {
        const DRIVE_FIXED: u32 = 3;
        // SAFETY: takes nothing
        let there = unsafe { GetLogicalDrives() };
        (0..26u8).filter(|i| there >> i & 1 == 1).filter_map(|i| {
            let letter = u16::from(b'A' + i);
            let mut at = [0u16; 512];
            // SAFETY: both names are NUL-terminated and the buffer's length in characters is passed along
            let real = unsafe { GetDriveTypeW([letter, b':'.into(), b'\\'.into(), 0].as_ptr()) == DRIVE_FIXED && QueryDosDeviceW([letter, b':'.into(), 0].as_ptr(), at.as_mut_ptr(), at.len() as u32) > 0 };
            (real && String::from_utf16_lossy(&at).starts_with(r"\Device\HarddiskVolume")).then(|| format!("{}:\\", char::from(b'A' + i)).into())
        }).collect()
    }

    pub fn free(path: &Path) -> Option<u64> {
        let mut dir = std::path::absolute(path).ok()?;
        while !dir.is_dir() { if !dir.pop() { return None; } }
        let mut w = wide(&dir).ok()?;
        // a UNC share needs the trailing backslash
        if w.len() >= 2 && w[w.len() - 2] != u16::from(b'\\') { w.insert(w.len() - 1, u16::from(b'\\')); }
        let mut free = 0u64;
        // SAFETY: `w` is NUL-terminated; the one out-pointer is a valid u64 and the others may be null
        let ok = unsafe { GetDiskFreeSpaceExW(w.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
        (ok != 0).then_some(free)
    }
}

// ── exe icons ──

/// An exe's icon at `size` px as PNG bytes (Windows only; None elsewhere or when the exe has no icon).
pub fn exe_icon_png(exe: &Path, size: u32) -> Option<Vec<u8>> {
    #[cfg(windows)]
    {
        let (w, h, px) = icon::rgba(exe, size as i32)?;
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, w, h);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut wr = enc.write_header().ok()?;
            wr.write_image_data(&px).ok()?;
            wr.finish().ok()?;
        }
        Some(out)
    }
    #[cfg(not(windows))]
    {
        let _ = (exe, size);
        None
    }
}

#[cfg(windows)]
mod icon {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use windows_sys::Win32::Graphics::Gdi::{
        DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, PrivateExtractIconsW, HICON, ICONINFO};

    /// The first icon of an exe at `size` px: (width, height, RGBA pixels, top row first).
    pub fn rgba(exe: &Path, size: i32) -> Option<(u32, u32, Vec<u8>)> {
        let wide: Vec<u16> = exe.as_os_str().encode_wide().chain(Some(0)).collect();
        let mut h: HICON = std::ptr::null_mut();
        let mut id = 0u32;
        // SAFETY: `wide` is a NUL-terminated path; one icon handle is written to `h`
        let n = unsafe { PrivateExtractIconsW(wide.as_ptr(), 0, size, size, &mut h, &mut id, 1, 0) };
        if n == 0 || n == u32::MAX || h.is_null() { return None; }
        // SAFETY: `h` is a valid icon handle until DestroyIcon
        let out = unsafe { pixels(h) };
        unsafe { DestroyIcon(h) };
        out
    }

    /// A bitmap's pixels as a 32-bit top-down BI_RGB DIB (BGRA).
    unsafe fn bits(dc: HDC, bmp: HBITMAP) -> Option<(i32, i32, Vec<u8>)> {
        let mut bm: BITMAP = std::mem::zeroed();
        if GetObjectW(bmp, std::mem::size_of::<BITMAP>() as i32, &mut bm as *mut BITMAP as *mut _) == 0 { return None; }
        let (w, h) = (bm.bmWidth, bm.bmHeight);
        if w <= 0 || h <= 0 || w > 1024 || h > 2048 { return None; }
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = w;
        info.bmiHeader.biHeight = -h;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB;
        let mut buf = vec![0u8; (w as usize) * (h as usize) * 4];
        let lines = GetDIBits(dc, bmp, 0, h as u32, buf.as_mut_ptr() as *mut _, &mut info, DIB_RGB_COLORS);
        (lines > 0).then_some((w, h, buf))
    }

    unsafe fn pixels(icon: HICON) -> Option<(u32, u32, Vec<u8>)> {
        let mut ii: ICONINFO = std::mem::zeroed();
        if GetIconInfo(icon, &mut ii) == 0 { return None; }
        let dc = GetDC(std::ptr::null_mut());
        let color = if ii.hbmColor.is_null() { None } else { bits(dc, ii.hbmColor) };
        let mask = if ii.hbmMask.is_null() { None } else { bits(dc, ii.hbmMask) };
        ReleaseDC(std::ptr::null_mut(), dc);
        if !ii.hbmColor.is_null() { DeleteObject(ii.hbmColor); }
        if !ii.hbmMask.is_null() { DeleteObject(ii.hbmMask); }
        let (w, h, mut px) = color?;
        if !px.chunks_exact(4).any(|p| p[3] != 0) {
            // an old-style icon without alpha: the mask's white pixels are the see-through ones
            match mask {
                Some((mw, mh, m)) if mw == w && mh >= h => {
                    for (i, p) in px.chunks_exact_mut(4).enumerate() { p[3] = if m[i * 4] == 0 { 255 } else { 0 }; }
                }
                _ => { for p in px.chunks_exact_mut(4) { p[3] = 255; } }
            }
        }
        for p in px.chunks_exact_mut(4) { p.swap(0, 2); }
        Some((w as u32, h as u32, px))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn reads_commands_and_holders() {
        assert_eq!(command_exe(r#""C:\Apps\gachamod\gachamod.exe" "%1""#).as_deref(), Some(r"C:\Apps\gachamod\gachamod.exe"));
        assert_eq!(command_exe(r"C:\Tools\Other.exe %1").as_deref(), Some(r"C:\Tools\Other.exe"));
        let me = Path::new(r"C:\Apps\gachamod\gachamod.exe");
        assert_eq!(holder(Some(r#""C:\APPS\gachamod\gachamod.exe" "%1""#), me), (true, None));
        assert_eq!(holder(Some(r#""C:\Tools\Other.exe" "%1""#), me), (false, Some("Other.exe".into())));
        // another copy of gachamod (moved, removed, a dev build) doesn't block this one
        assert_eq!(holder(Some(r#""Z:\gone\gachamod.exe" "%1""#), me), (false, None));
        assert_eq!(holder(Some(r#""D:\src\gachamod\target\debug\gachamod.exe" "%1""#), me), (false, None));
        assert_eq!(holder(None, me), (false, None));
    }

    #[test]
    fn copy_through_copies_read_only_files_too() {
        let d = tempfile::tempdir().unwrap();
        let (from, to) = (d.path().join("a.dds"), d.path().join("b.dds"));
        std::fs::write(&from, "texture").unwrap();
        let mut p = std::fs::metadata(&from).unwrap().permissions();
        p.set_readonly(true);
        std::fs::set_permissions(&from, p).unwrap();
        assert_eq!(copy_through(&from, &to).unwrap(), 7);
        assert!(std::fs::metadata(&to).unwrap().permissions().readonly());
        assert_eq!(std::fs::read(&to).unwrap(), b"texture");
        #[cfg(windows)]
        for f in [&from, &to] { #[allow(clippy::permissions_set_readonly_false)] { let mut p = std::fs::metadata(f).unwrap().permissions(); p.set_readonly(false); std::fs::set_permissions(f, p).unwrap(); } }
    }

    /// `cargo test --release -p gacha-core speed_of_a_move_to_another_drive -- --ignored --nocapture`
    #[test]
    #[ignore = "writes 3 GB; run it to measure"]
    fn speed_of_a_move_to_another_drive() {
        let d = tempfile::tempdir().unwrap();
        let from = d.path().join("mod");
        std::fs::create_dir(&from).unwrap();
        // 300 files, 500 MB, as mods are: a few big textures and buffers, many small files
        let sizes: Vec<usize> = (0..300).map(|n| match n % 30 { 0 => 22_000_000, 1..=4 => 5_500_000, 5..=9 => 1_100_000, _ => 26_000 }).collect();
        let mut x = 1u32;
        for (n, len) in sizes.iter().enumerate() {
            let b: Vec<u8> = (0..*len).map(|_| { x = x.wrapping_mul(1664525).wrapping_add(1013904223); (x >> 24) as u8 }).collect();
            std::fs::write(from.join(format!("{n}.dds")), b).unwrap();
        }
        println!("{} files, {:.0} MB", sizes.len(), sizes.iter().sum::<usize>() as f64 / 1e6);
        for round in 0..3 {
            for (what, copy) in [("plain", (|a, b| std::fs::copy(a, b)) as fn(&Path, &Path) -> std::io::Result<u64>), ("written through", copy_through)] {
                let to = d.path().join(format!("{what} {round}"));
                std::fs::create_dir(&to).unwrap();
                let t = std::time::Instant::now();
                for n in 0..sizes.len() { copy(&from.join(format!("{n}.dds")), &to.join(format!("{n}.dds"))).unwrap(); }
                let copied = t.elapsed();
                flush_dir(&to);
                println!("{what}: {copied:.2?}, the folder {:.2?}", t.elapsed() - copied);
                std::fs::remove_dir_all(&to).unwrap();
            }
        }
    }

    #[test]
    fn rename_new_never_replaces() {
        let root = std::env::temp_dir().join(format!("gachamod-rn-{}-{}", std::process::id(), crate::db::now()));
        std::fs::create_dir_all(root.join("dir")).unwrap();
        std::fs::write(root.join("a.txt"), "new").unwrap();
        std::fs::write(root.join("b.txt"), "keep").unwrap();
        let e = rename_new(&root.join("a.txt"), &root.join("b.txt")).unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read_to_string(root.join("b.txt")).unwrap(), "keep");
        assert!(rename_new(&root.join("a.txt"), &root.join("dir")).is_err());
        assert!(root.join("dir").is_dir() && root.join("a.txt").is_file());
        // an empty folder in the way isn't replaced either
        std::fs::create_dir(root.join("empty")).unwrap();
        assert!(rename_new(&root.join("dir"), &root.join("empty")).is_err());
        rename_new(&root.join("a.txt"), &root.join("c.txt")).unwrap();
        assert_eq!(std::fs::read_to_string(root.join("c.txt")).unwrap(), "new");
        // long paths work
        let deep = root.join("x".repeat(120)).join("y".repeat(120));
        std::fs::create_dir_all(&deep).unwrap();
        rename_new(&root.join("c.txt"), &deep.join("c.txt")).unwrap();
        assert!(deep.join("c.txt").is_file());
        assert!(free_space(&root.join("not-made-yet").join("x")).is_some_and(|f| f > 0) || cfg!(not(windows)));
        assert!(ensure_room(&root, 0).is_ok());
        assert!(ensure_room(&root, u64::MAX / 2).is_err() || cfg!(not(windows)));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(windows)]
    #[test]
    fn takes_an_exe_icon() {
        let root = std::env::var_os("SystemRoot").map(std::path::PathBuf::from).unwrap_or_else(|| r"C:\Windows".into());
        let png = exe_icon_png(&root.join("explorer.exe"), 256).expect("explorer.exe has an icon");
        assert_eq!(&png[1..4], b"PNG");
        // width and height from the IHDR chunk
        assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), 256);
        assert!(exe_icon_png(&root.join("no-such-file.exe"), 256).is_none());
    }

    #[cfg(windows)]
    #[test]
    fn registers_into_a_throwaway_key() {
        let base = format!(r"Software\gachamod-test-{}-{}", std::process::id(), crate::db::now());
        let root = reg::hkcu();
        let exe = Path::new(r"C:\Apps\gachamod\gachamod.exe");
        let before = reg::status(&root, &base, exe);
        assert!(before.iter().all(|i| !i.ours && i.owner.is_none()));
        reg::register(&root, &base, exe, SCHEME_ID).unwrap();
        reg::register(&root, &base, exe, FILE_ID).unwrap();
        let after = reg::status(&root, &base, exe);
        assert!(after.iter().find(|i| i.id == SCHEME_ID).unwrap().ours);
        assert!(after.iter().find(|i| i.id == FILE_ID).unwrap().ours);
        // both pack extensions open with it, the old one too
        let class_of = |ext: &str| root.open_subkey(format!(r"{base}\{ext}")).ok().and_then(|k| k.get_value::<String, _>("").ok());
        assert_eq!(class_of(".gmod").as_deref(), Some(PROG_ID));
        assert_eq!(class_of(".gachamod").as_deref(), Some(PROG_ID));
        let other = reg::status(&root, &base, Path::new(r"C:\Else\gachamod.exe"));
        assert!(!other.iter().find(|i| i.id == SCHEME_ID).unwrap().ours);
        assert!(reg::register(&root, &base, exe, "nope").is_err());
        // off removes both, and leaves another program's entry alone
        reg::unregister(&root, &base, SCHEME_ID).unwrap();
        reg::unregister(&root, &base, FILE_ID).unwrap();
        assert!(class_of(".gmod").is_none() && class_of(".gachamod").is_none());
        assert!(reg::status(&root, &base, exe).iter().all(|i| !i.ours && i.owner.is_none()));
        let other = Path::new(r"C:\Tools\Other.exe");
        reg::register(&root, &base, other, SCHEME_ID).unwrap();
        reg::unregister(&root, &base, SCHEME_ID).unwrap();
        assert_eq!(reg::status(&root, &base, exe)[0].owner.as_deref(), Some("Other.exe"));
        let _ = root.delete_subkey_all(&base);
        assert!(root.open_subkey(&base).is_err());
    }
}
