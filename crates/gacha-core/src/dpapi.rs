//! Windows' data protection (DPAPI): bytes only this Windows user can read back, for secrets kept on disk like the
//! AI helper's Gemini key. Linux has no such call that is always there, so the bytes stay as they are and the file
//! is made readable by this user alone (`write_private`), the way `~/.netrc` and SSH keys are kept.
//! Owner: SETTINGS/AI area.
#[cfg(windows)]
use crate::error::Error;
use crate::error::Result;

#[cfg(windows)]
fn run(data: &[u8], seal: bool) -> Result<Vec<u8>> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN};
    let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
    let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
    // SAFETY: the input blob points at `data`, which outlives the call; the output is allocated by the system and
    // freed below with LocalFree after copying it out
    let ok = unsafe {
        if seal {
            CryptProtectData(&input, std::ptr::null(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        } else {
            CryptUnprotectData(&input, std::ptr::null_mut(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        }
    };
    if ok == 0 || out.pbData.is_null() {
        let text = if seal { "Windows couldn't encrypt the key, so it wasn't saved" } else { "Windows couldn't decrypt the saved key. Enter it again" };
        return Err(Error::Invalid(text.into()));
    }
    // SAFETY: on success the system set pbData to cbData readable bytes
    let bytes = unsafe { std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec() };
    unsafe { LocalFree(out.pbData as _) };
    Ok(bytes)
}

#[cfg(not(windows))]
fn run(data: &[u8], _: bool) -> Result<Vec<u8>> { Ok(data.to_vec()) }

/// Write a secret's file: whole or not at all, and on Linux readable by this user only from the moment it exists.
pub fn write_private(path: &std::path::Path, sealed: &[u8]) -> Result<()> {
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let tmp = path.with_extension("tmp");
        let _ = std::fs::remove_file(&tmp);
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp)?;
        f.write_all(sealed)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)?;
        Ok(())
    }
    #[cfg(not(unix))]
    { crate::xxmi::write_atomic(path, sealed) }
}

pub fn protect(data: &[u8]) -> Result<Vec<u8>> {
    run(data, true)
}

pub fn unprotect(data: &[u8]) -> Result<Vec<u8>> {
    run(data, false)
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn round_trips() {
        let sealed = super::protect(b"AIza-test").unwrap();
        assert_ne!(sealed, b"AIza-test");
        assert_eq!(super::unprotect(&sealed).unwrap(), b"AIza-test");
    }
}

#[cfg(all(test, unix))]
mod unix_tests {
    #[test]
    fn a_secret_file_is_this_users_alone() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("key.bin");
        super::write_private(&file, &super::protect(b"AIza-test").unwrap()).unwrap();
        super::write_private(&file, &super::protect(b"AIza-two").unwrap()).unwrap();
        assert_eq!(super::unprotect(&std::fs::read(&file).unwrap()).unwrap(), b"AIza-two");
        assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
    }
}
