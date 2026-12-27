//! Starting a program that was just saved, without anybody swapping it first. gachamod and gachamod setup both do this
//! when they update, repair or uninstall, often as administrator, while every other program of the player can write to
//! %TEMP% and to gachamod's own folder. The rules (docs/security.md, "Updates"):
//!
//! - A file goes into a new folder with a random name (`Folder`). As administrator, only administrators can write there.
//! - It's opened so that others can only read it, then checked, and stays open until it has started (`Held`).
//! - A program nobody can vouch for never gets administrator rights from gachamod (`start_as_user`).
#![cfg(windows)]

mod folder;
mod held;
mod user;

pub use folder::{guarded, hold_folder, ours, sweep, Folder};
pub use held::Held;
pub use user::{elevated, start_as_user, AsUser};

use sha2::{Digest, Sha256};
use std::ffi::OsStr;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;

/// `bytes` are the file with this SHA-256. No hash (a build without one): nobody knows, so no.
pub fn is_file(bytes: &[u8], sha256: Option<&str>) -> bool {
    sha256.is_some_and(|want| want.eq_ignore_ascii_case(&hex::encode(Sha256::digest(bytes))))
}

/// The Windows folder. Asked from Windows, not from %SystemRoot%, which a player's own environment can change.
pub fn windows_dir() -> PathBuf {
    let mut buf = [0u16; 1024];
    // SAFETY: a live buffer and its length; a longer path gives a length past it, which `get` refuses.
    let n = unsafe { windows_sys::Win32::System::SystemInformation::GetSystemWindowsDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    buf.get(..n).filter(|p| !p.is_empty()).map_or_else(|| PathBuf::from(r"C:\Windows"), |p| std::ffi::OsString::from_wide(p).into())
}

fn wide(s: impl AsRef<OsStr>) -> Vec<u16> { s.as_ref().encode_wide().chain(Some(0)).collect() }

#[cfg(test)]
mod tests;
