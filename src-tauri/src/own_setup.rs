//! gachamod setup, the setup.exe the installer puts next to gachamod, and starting it or an update's installer from
//! gachamod. Any program of the player can write to gachamod's folder and to %TEMP%, so a gachamod that runs as
//! administrator hands its rights on only to what it knows: the setup.exe it was built with, and an installer whose
//! signature the updater checked, both started from a folder only administrators can write to (crates/gacha-trust).
use crate::commands::app::Then;
use gacha_core::logs;
use gacha_trust::Folder;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The SHA-256 of the setup.exe in this gachamod's installer, from scripts/build-installer.mjs. A build without the
/// installer has none.
const SHIPPED: Option<&str> = option_env!("GACHAMOD_SETUP_SHA256");

/// An older setup.exe ignores `--apply` and would open its usual window instead (src-setup cli.rs APPLY_MARK), and one
/// without `--quiet` and `--open-background` would show its window and leave gachamod closed (APPLY_QUIET_MARK).
const KNOWS_APPLY: &[u8] = b"gachamod-setup:apply-v1";
const KNOWS_QUIET: &[u8] = b"gachamod-setup:apply-quiet-v1";

/// setup.exe next to gachamod (an installed copy has it; a dev build doesn't). None for a sandbox copy, which runs the
/// real gachamod's program and must never repair, update or uninstall it.
pub fn find() -> Option<PathBuf> {
    if gacha_core::sandbox::on() { return None; }
    let exe = std::env::current_exe().ok()?.parent()?.join("setup.exe");
    exe.exists().then_some(exe)
}

/// The one this gachamod came with. Another one is there when the installer couldn't replace it, or when some program did.
fn shipped(bytes: &[u8]) -> bool { gacha_trust::is_file(bytes, std::hint::black_box(SHIPPED)) }

/// A copy of setup.exe in `folder`, working on gachamod's own folder the way setup's copies in %TEMP% do (`--from`).
fn copy_of(setup: &Path, bytes: &[u8], folder: &Folder) -> std::io::Result<(Command, gacha_trust::Held)> {
    let copy = folder.put("gachamod-setup.exe", bytes)?;
    let mut cmd = Command::new(copy.path());
    cmd.arg("--from").arg(setup.parent().unwrap_or(setup)).current_dir(folder.path());
    Ok((cmd, copy))
}

/// Open setup's window, for repair or uninstall.
pub fn open(setup: &Path) -> std::io::Result<()> {
    if !gacha_trust::elevated() { return Command::new(setup).spawn().map(|_| ()); }
    let bytes = std::fs::read(setup)?;
    if !shipped(&bytes) {
        logs::warn("setup.exe isn't the one this gachamod came with, so it opens without administrator rights");
        return gacha_trust::start_as_user(setup, "").map(|_| ()).map_err(std::io::Error::other);
    }
    let folder = Folder::new()?;
    let (mut cmd, _held) = copy_of(setup, &bytes, &folder)?;
    cmd.spawn()?;
    folder.keep();
    Ok(())
}

/// Start setup to install a downloaded update (`commands::app::hand_to_setup`). False: nothing was started.
pub fn apply(version: &str, installer: &[u8], signature: &str, then: Then) -> bool {
    let Some(setup) = find() else { return false };
    let Ok(prog) = std::fs::read(&setup) else { return false };
    let knows = |mark: &[u8]| prog.windows(mark.len()).any(|w| w == mark);
    if !knows(KNOWS_APPLY) || (then == Then::Background && !knows(KNOWS_QUIET)) { return false; }
    let admin = gacha_trust::elevated();
    if admin && !shipped(&prog) {
        logs::warn("Update: setup.exe isn't the one this gachamod came with, so it doesn't get administrator rights");
        return false;
    }
    let started = (|| {
        let folder = Folder::new()?;
        // held until setup has started. It holds and checks them again
        let exe = folder.put(&file_name(version), installer)?;
        let sig = folder.put("update.sig", signature.as_bytes())?;
        let (mut cmd, _held) = if admin { copy_of(&setup, &prog, &folder).map(|(c, h)| (c, Some(h)))? } else { (Command::new(&setup), None) };
        cmd.arg("--apply").arg(exe.path()).arg("--sig").arg(sig.path()).arg("--apply-version").arg(version);
        match then {
            Then::Closed => {}
            Then::Open => { cmd.arg("--open"); }
            Then::Background => { cmd.arg("--quiet").arg("--open-background"); }
        }
        cmd.spawn()?;
        // setup clears it away
        folder.keep();
        std::io::Result::Ok(())
    })();
    if let Err(e) = &started { logs::warn(format!("Update: setup didn't start: {e}")); }
    started.is_ok()
}

/// From a gachamod that runs as administrator, start an update's installer without setup, with NSIS's own progress
/// window. The updater's own install does the same from %TEMP%, where the file could be swapped. `reopen`: NSIS opens
/// the new version as the signed-in user.
pub fn install(version: &str, installer: &[u8], reopen: bool) -> std::io::Result<()> {
    if gacha_core::sandbox::on() { return Err(std::io::ErrorKind::PermissionDenied.into()); }
    // a zipped installer is from before setup knew --apply
    if !installer.starts_with(b"MZ") { return Err(std::io::ErrorKind::InvalidData.into()); }
    let folder = Folder::new()?;
    let exe = folder.put(&file_name(version), installer)?;
    Command::new(exe.path()).raw_arg(if reopen { "/P /UPDATE /R" } else { "/P /UPDATE" }).spawn()?;
    // it runs from there now; a later setup sweeps it
    folder.keep();
    Ok(())
}

fn file_name(version: &str) -> String { format!("gachamod_{version}_x64-setup.exe") }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_swapped_setup_isnt_the_shipped_one() {
        // a build without the installer can't vouch for any setup.exe
        let Some(sha) = SHIPPED else { assert!(!shipped(b"any")); return };
        assert_eq!(sha.len(), 64);
        assert!(!shipped(b"any"));
    }

    #[test]
    fn setups_copy_works_on_gachamods_folder() {
        let setup = Path::new(r"C:\Users\Имя 名前\AppData\Local\gachamod\setup.exe");
        let folder = Folder::in_temp().unwrap();
        let (cmd, held) = copy_of(setup, b"MZ setup", &folder).unwrap();
        assert_eq!(cmd.get_program(), held.path());
        assert_eq!(cmd.get_args().collect::<Vec<_>>(), ["--from", r"C:\Users\Имя 名前\AppData\Local\gachamod"]);
        assert_eq!(held.read().unwrap(), b"MZ setup");
        assert!(std::fs::write(held.path(), b"MZ evil").is_err());
    }

    #[test]
    fn a_zipped_update_isnt_started() { assert!(install("1.2.3", b"PK\x03\x04", false).is_err()); }
}
