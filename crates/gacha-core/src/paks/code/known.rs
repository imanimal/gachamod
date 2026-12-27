//! The programs of mods that gachamod brought into the library itself, by what they hold (SHA-256).
//!
//! The library lies where any program can write, and a gachamod that runs as administrator copies from there into a game that does too. So
//! that nothing gets those rights by lying there, an administrator's gachamod only takes programs it noted, in the machine's part of the
//! registry. One that came or changed in another way waits until the player says it's theirs (`super::mine`). Without those rights gachamod can't
//! hand any on, and asks nothing.
use crate::error::Result;
use std::collections::BTreeSet;
use std::path::Path;

/// None: every program may go in.
pub fn all(data: &Path) -> Option<BTreeSet<String>> { admin().then(|| locked::all(data)) }
pub fn add(data: &Path, shas: impl Iterator<Item = String>) -> Result<()> { if admin() { locked::add(data, shas) } else { Ok(()) } }
/// A reset forgets them all, and so does the uninstaller (src-setup jobs.rs).
pub fn forget(data: &Path) { if admin() { locked::forget(data); } }

#[cfg(not(test))]
fn admin() -> bool { static A: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); !crate::sandbox::on() && *A.get_or_init(crate::devtools::self_elevated) }
#[cfg(test)]
thread_local! { pub static ADMIN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
#[cfg(test)]
fn admin() -> bool { ADMIN.with(|a| a.get()) }

#[cfg(all(windows, not(test)))]
mod locked {
    use super::*;
    use winreg::{enums::*, RegKey};
    const KEY: &str = r"SOFTWARE\gachamod\Programs";
    pub fn all(_: &Path) -> BTreeSet<String> {
        RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(KEY, KEY_READ).map(|k| k.enum_values().flatten().map(|(sha, _)| sha).collect()).unwrap_or_default()
    }
    pub fn add(_: &Path, shas: impl Iterator<Item = String>) -> Result<()> {
        let (k, _) = RegKey::predef(HKEY_LOCAL_MACHINE).create_subkey(KEY)?;
        for sha in shas { k.set_value(sha, &"")?; }
        Ok(())
    }
    pub fn forget(_: &Path) { let _ = RegKey::predef(HKEY_LOCAL_MACHINE).delete_subkey_all(KEY); }
}
/// Tests: a file beside the data folder stands in for it. Elsewhere there is no such place.
#[cfg(any(test, not(windows)))]
mod locked {
    use super::*;
    fn at(data: &Path) -> std::path::PathBuf { data.with_file_name("locked.txt") }
    pub fn all(data: &Path) -> BTreeSet<String> { std::fs::read_to_string(at(data)).unwrap_or_default().lines().map(str::to_string).collect() }
    pub fn add(data: &Path, shas: impl Iterator<Item = String>) -> Result<()> { let mut a = all(data); a.extend(shas); std::fs::write(at(data), a.into_iter().collect::<Vec<_>>().join("\n"))?; Ok(()) }
    pub fn forget(data: &Path) { let _ = std::fs::remove_file(at(data)); }
}
