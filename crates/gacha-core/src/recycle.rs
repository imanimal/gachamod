//! Deleting through the Recycle Bin (the desktop's trash on Linux), for files the user might want back (an
//! uninstalled mod loader's files, a config they edited). Owner: SYSTEM.
use crate::error::{Error, Result};
use std::path::{Path, PathBuf};

/// Send `paths` (files or folders) to the Recycle Bin, without asking or showing progress. Paths that don't exist
/// are skipped. Windows deletes for good, without a word, what its Recycle Bin can't take: anything on a drive with no
/// bin (a USB stick, a network share, or the bin turned off there) and anything bigger than the bin holds. Those are
/// refused here and left where they are.
pub fn to_recycle_bin(paths: &[PathBuf]) -> Result<()> {
    let paths: Vec<&PathBuf> = paths.iter().filter(|p| p.exists()).collect();
    if paths.is_empty() { return Ok(()); }
    if let Some(sandbox) = crate::sandbox::root() { return own_bin(&sandbox, &paths); }
    #[cfg(windows)]
    crate::progress::aside(0.0, 0.3, || -> Result<()> { for p in crate::progress::each(&paths) {
        let Some(room) = bin::room(p) else { continue };
        if room == 0 {
            return Err(Error::Invalid(format!("{} is on a drive with no Recycle Bin, so Windows would delete it for good. gachamod left it where it is", name(p))));
        }
        if bin::size(p) > room {
            return Err(Error::Invalid(format!("{} is bigger than the drive's Recycle Bin holds, so Windows would delete it for good. gachamod left it where it is", name(p))));
        }
    } Ok(()) })?;
    crate::progress::part(0.3, 1.0, || imp(&paths))
}

/// A sandbox copy (sandbox.rs) has a bin of its own, `<sandbox>/Recycle Bin`: nothing it deletes ends up in the PC's.
fn own_bin(sandbox: &Path, paths: &[&PathBuf]) -> Result<()> {
    if paths.iter().any(|p| !crate::sandbox::allows(p)) { crate::sandbox::refuse(crate::sandbox::NO_OUTSIDE)?; }
    let bin = sandbox.join("Recycle Bin").join(crate::library::new_id());
    for (n, p) in paths.iter().enumerate() {
        crate::progress::count(n, paths.len());
        let to = bin.join(n.to_string());
        std::fs::create_dir_all(&to)?;
        std::fs::rename(p, to.join(p.file_name().unwrap_or_default()))?;
    }
    Ok(())
}

/// What the Recycle Bin on a path's drive can take.
#[cfg(windows)]
mod bin {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetVolumePathNameW(file: *const u16, out: *mut u16, len: u32) -> i32;
        fn GetVolumeNameForVolumeMountPointW(mount: *const u16, out: *mut u16, len: u32) -> i32;
        fn GetDriveTypeW(root: *const u16) -> u32;
    }
    const DRIVE_FIXED: u32 = 3;

    fn text(buf: &[u16]) -> String { String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0).unwrap_or(buf.len())]) }

    /// Bytes the bin on `path`'s drive holds: 0 when that drive has none or it's turned off there, None when Windows
    /// doesn't say (then the bin is trusted, as before).
    pub fn room(path: &Path) -> Option<u64> {
        let abs = std::path::absolute(path).ok()?;
        let p: Vec<u16> = abs.as_os_str().encode_wide().chain(Some(0)).collect();
        let mut root = [0u16; 1024];
        // SAFETY: a NUL-terminated path and a buffer whose length in characters is passed along
        if unsafe { GetVolumePathNameW(p.as_ptr(), root.as_mut_ptr(), root.len() as u32) } == 0 { return None; }
        // SAFETY: `root` is NUL-terminated by the call above
        if unsafe { GetDriveTypeW(root.as_ptr()) } != DRIVE_FIXED { return Some(0); }
        let mut vol = [0u16; 128];
        // SAFETY: as above
        if unsafe { GetVolumeNameForVolumeMountPointW(root.as_ptr(), vol.as_mut_ptr(), vol.len() as u32) } == 0 { return None; }
        let vol = text(&vol);
        let guid = &vol[vol.find('{')?..=vol.find('}')?];
        let key = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
            .open_subkey(format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket\Volume\{guid}")).ok()?;
        if key.get_value::<u32, _>("NukeOnDelete").unwrap_or(0) != 0 { return Some(0); }
        key.get_value::<u32, _>("MaxCapacity").ok().map(|mb| u64::from(mb) << 20)
    }

    /// Bytes under `path`, links not followed.
    pub fn size(path: &Path) -> u64 {
        walkdir::WalkDir::new(path).follow_links(false).into_iter().flatten()
            .filter(|e| e.file_type().is_file()).filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum()
    }
}

/// A few at a time, so a job can say how far it is. Windows stops at the first one it can't move, and so does this.
#[cfg(windows)]
fn imp(paths: &[&PathBuf]) -> Result<()> {
    for (n, some) in paths.chunks(20).enumerate() {
        crate::progress::count(n * 20, paths.len());
        let Err(r) = shell_delete(some) else { continue };
        let still: Vec<String> = paths.iter().filter(|p| p.exists()).map(|p| name(p)).collect();
        return Err(Error::Invalid(if still.is_empty() {
            format!("Windows couldn't move the files to the Recycle Bin (error {r})")
        } else {
            format!("Windows couldn't move {} to the Recycle Bin. A program may have it open", still.join(", "))
        }));
    }
    crate::progress::count(paths.len(), paths.len());
    Ok(())
}

/// Windows' own delete with undo. The error is the shell's number for it.
#[cfg(windows)]
fn shell_delete(paths: &[&PathBuf]) -> std::result::Result<(), i32> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::{SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FO_DELETE, SHFILEOPSTRUCTW};
    // one string of null-separated paths with two nulls at the end
    let mut from: Vec<u16> = Vec::new();
    for p in paths {
        let abs = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
        from.extend(abs.as_os_str().encode_wide());
        from.push(0);
    }
    from.push(0);
    let mut op = SHFILEOPSTRUCTW {
        hwnd: std::ptr::null_mut(),
        wFunc: FO_DELETE,
        pFrom: from.as_ptr(),
        pTo: std::ptr::null(),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT) as u16,
        fAnyOperationsAborted: 0,
        hNameMappings: std::ptr::null_mut(),
        lpszProgressTitle: std::ptr::null(),
    };
    let r = unsafe { SHFileOperationW(&mut op) };
    if r != 0 || op.fAnyOperationsAborted != 0 { Err(r) } else { Ok(()) }
}

/// Linux and macOS: the desktop's trash (on Linux the freedesktop one, `~/.local/share/Trash` or `.Trash-<uid>` on
/// the path's own drive). A path it can't take is left where it is.
#[cfg(not(windows))]
fn imp(paths: &[&PathBuf]) -> Result<()> {
    trash::delete_all(paths).map_err(|e| {
        let still: Vec<String> = paths.iter().filter(|p| p.exists()).map(|p| name(p)).collect();
        Error::Invalid(if still.is_empty() { format!("Couldn't move the files to the trash ({e})") } else { format!("Couldn't move {} to the trash ({e})", still.join(", ")) })
    })
}

fn name(p: &Path) -> String { p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string()) }

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn a_sandbox_has_a_bin_of_its_own() {
        let (d, real) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        for at in [d.path().join("a").join("mod.ini"), d.path().join("b").join("mod.ini"), real.path().join("mod.ini")] {
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(at, "x").unwrap();
        }
        crate::sandbox::with_root(d.path(), || {
            to_recycle_bin(&["a", "b"].map(|n| d.path().join(n).join("mod.ini"))).unwrap();
            assert!(to_recycle_bin(&[real.path().join("mod.ini")]).is_err());
        });
        let bin: Vec<_> = walkdir::WalkDir::new(d.path().join("Recycle Bin")).into_iter().flatten().filter(|e| e.file_type().is_file()).collect();
        assert_eq!(bin.len(), 2);
        assert!(!d.path().join("a").join("mod.ini").exists() && real.path().join("mod.ini").is_file());
    }

    /// As in one call to Windows, the one in use stops it and what comes after stays, also past the first few. It is
    /// the first one here, so nothing goes to the real Recycle Bin.
    #[test]
    fn stops_at_a_file_in_use() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = tempfile::tempdir().unwrap();
        let paths: Vec<PathBuf> = (0..30).map(|n| d.path().join(format!("{n}.zip"))).collect();
        for p in &paths { std::fs::write(p, "x").unwrap(); }
        let _open = std::fs::OpenOptions::new().read(true).share_mode(0).open(&paths[0]).unwrap();
        assert!(to_recycle_bin(&paths).is_err());
        assert!(paths.iter().all(|p| p.exists()));
    }
}
