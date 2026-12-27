use super::folder::{real, sweep_in, RULES};
use super::*;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

/// This test program, started again by the tests below as the harmless program that gets installed: it writes its
/// path into the file GM_STAND_IN names. On its own it does nothing.
#[test]
fn stand_in() {
    let Some(out) = std::env::var_os("GM_STAND_IN") else { return };
    fs::write(out, std::env::current_exe().unwrap().to_string_lossy().as_bytes()).unwrap();
}

fn start(exe: &Path, out: &Path) -> bool {
    Command::new(exe).args(["--exact", "tests::stand_in"]).env("GM_STAND_IN", out).status().unwrap().success()
}

fn me() -> Vec<u8> { fs::read(std::env::current_exe().unwrap()).unwrap() }

/// A junction, which any program can make without being administrator.
fn junction(link: &Path, to: &Path) {
    let made = Command::new("cmd").args(["/d", "/c", "mklink", "/J"]).arg(link).arg(to).output().unwrap();
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
}

/// Everything another program could do to put its own file in place of `file`.
fn cannot_be_swapped(file: &Path) {
    let evil = file.with_file_name("evil.exe");
    let away = file.with_file_name("away.exe");
    let folder = file.parent().unwrap();
    let before = fs::read(file).unwrap();
    // in a folder with rules of its own the other program can't even save there
    let _ = fs::write(&evil, b"evil");
    assert!(fs::write(file, b"evil").is_err(), "written over");
    assert!(fs::OpenOptions::new().append(true).open(file).is_err(), "opened for writing");
    assert!(fs::remove_file(file).is_err(), "deleted");
    assert!(fs::rename(file, &away).is_err(), "renamed");
    assert!(fs::rename(&evil, file).is_err(), "replaced");
    assert!(fs::rename(folder, folder.with_file_name("elsewhere")).is_err(), "folder renamed");
    assert_eq!(fs::read(file).unwrap(), before, "others can still read it");
    let _ = fs::remove_file(&evil);
}

#[test]
fn a_held_file_cant_be_swapped_and_still_starts() {
    let d = tempfile::tempdir().unwrap();
    // a folder name like a player's: spaces and other alphabets
    for name in ["plain", "with a space", "Имя 名前 é&%TEMP%"] {
        let base = d.path().join(name);
        fs::create_dir(&base).unwrap();
        let folder = Folder::make(&base, None).unwrap();
        let held = folder.put("gachamod_1.2.3_x64-setup.exe", &me()).unwrap();
        cannot_be_swapped(held.path());
        assert!(fs::rename(&base, d.path().join("elsewhere")).is_err(), "a folder further up renamed");
        let out = d.path().join("started.txt");
        assert!(start(held.path(), &out), "{name}");
        assert_eq!(Path::new(&fs::read_to_string(&out).unwrap()), held.path());
        cannot_be_swapped(held.path());
        // the same attempts work once nobody holds it, so the checks above are worth something
        let path = held.path().to_path_buf();
        drop(held);
        fs::write(&path, b"evil").unwrap();
        fs::rename(&path, path.with_file_name("away.exe")).unwrap();
        let at = folder.path().to_path_buf();
        drop(folder);
        assert!(!at.exists(), "the folder goes with what's in it");
    }
}

#[test]
fn a_file_swapped_before_it_was_held_is_refused() {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("setup.exe");
    fs::write(&file, b"evil").unwrap();
    assert_eq!(Held::open_same(&file, b"good").unwrap_err().kind(), std::io::ErrorKind::InvalidData);
    fs::write(&file, b"good").unwrap();
    assert_eq!(Held::open_same(&file, b"good").unwrap().read().unwrap(), b"good");
}

#[test]
fn a_file_somebody_put_there_first_isnt_used() {
    let d = tempfile::tempdir().unwrap();
    let folder = Folder::make(d.path(), None).unwrap();
    fs::write(folder.path().join("setup.exe"), b"evil").unwrap();
    assert!(folder.put("setup.exe", b"good").is_err());
}

#[test]
fn every_folder_is_new_with_a_random_name() {
    let d = tempfile::tempdir().unwrap();
    let (a, b) = (Folder::make(d.path(), None).unwrap(), Folder::make(d.path(), None).unwrap());
    assert_ne!(a.path(), b.path());
    let name = a.path().file_name().unwrap().to_string_lossy().into_owned();
    assert_eq!(name.strip_prefix("gachamod-setup-").unwrap().len(), 32, "{name}");
    // a folder or a junction somebody put there first
    let theirs = d.path().join("theirs");
    fs::create_dir(&theirs).unwrap();
    junction(&d.path().join("link"), &theirs);
    for there in ["theirs", "link"] {
        for rules in [None, Some(RULES)] {
            let e = Folder::make_at(d.path().join(there), rules).unwrap_err();
            assert_eq!(e.kind(), std::io::ErrorKind::AlreadyExists, "{there}");
        }
    }
    assert!(theirs.exists());
}

#[test]
fn a_junction_on_the_way_cant_lead_elsewhere_later() {
    let d = tempfile::tempdir().unwrap();
    let (first, second, link) = (d.path().join("first"), d.path().join("second"), d.path().join("link"));
    for p in [&first, &second] { fs::create_dir(p).unwrap(); }
    junction(&link, &first);
    let folder = Folder::make(&real(&link).unwrap(), None).unwrap();
    let held = folder.put("setup.exe", b"good").unwrap();
    // the junction now leads to a folder with the same names and another file
    fs::remove_dir(&link).unwrap();
    junction(&link, &second);
    let theirs = second.join(folder.path().file_name().unwrap());
    fs::create_dir(&theirs).unwrap();
    fs::write(theirs.join("setup.exe"), b"evil").unwrap();
    assert_eq!(fs::read(held.path()).unwrap(), b"good");
    assert!(held.path().starts_with(real(&first).unwrap()), "{}", held.path().display());
}

#[test]
fn a_held_folder_stays_the_one_that_was_looked_at() {
    let d = tempfile::tempdir().unwrap();
    let (first, second, link) = (d.path().join("first"), d.path().join("second"), d.path().join("link"));
    for p in [&first, &second] { fs::create_dir_all(p.join("mods")).unwrap(); }
    junction(&link, &first);
    let (at, held) = hold_folder(&link.join("mods")).unwrap();
    assert_eq!(at, real(&first).unwrap().join("mods"), "its real path");
    // the junction leads elsewhere now, and the held one can't go away
    fs::remove_dir(&link).unwrap();
    junction(&link, &second);
    assert!(fs::rename(&at, first.join("away")).is_err() && fs::remove_dir(&at).is_err() && fs::rename(&first, d.path().join("away")).is_err());
    fs::write(at.join("a.pak"), b"a").unwrap();
    fs::remove_file(at.join("a.pak")).unwrap();
    drop(held);
    fs::rename(&at, first.join("away")).unwrap();
    assert!(hold_folder(&d.path().join("nothing")).is_err());
}

/// The rules of the folder an administrator gets, tried by this program, which isn't one.
#[test]
fn only_an_administrator_can_write_to_the_guarded_folder() {
    if elevated() { return; } // `as_administrator` covers it
    let d = tempfile::tempdir().unwrap();
    // without the owner part, which only an administrator can set: even the owner can't write, and can't change the rules
    let folder = Folder::make(d.path(), Some(RULES)).unwrap();
    assert_eq!(folder.put("version.dll", b"evil").unwrap_err().kind(), std::io::ErrorKind::PermissionDenied);
    assert!(fs::create_dir(folder.path().join("sub")).is_err());
    assert!(fs::rename(folder.path(), d.path().join("away")).is_err());
    let changed = Command::new("icacls").arg(folder.path()).args(["/grant", "*S-1-1-0:(OI)(CI)F"]).output().unwrap();
    assert!(!changed.status.success(), "the rules were changed");
    assert!(fs::read_dir(folder.path()).is_ok(), "reading is fine");
}

#[test]
fn old_folders_go_and_a_junction_goes_without_what_it_leads_to() {
    let d = tempfile::tempdir().unwrap();
    let (base, theirs) = (d.path().join("temp"), d.path().join("theirs"));
    for p in [&base, &theirs] { fs::create_dir(p).unwrap(); }
    fs::write(theirs.join("keep.txt"), b"keep").unwrap();
    for n in ["gachamod-setup-1", "gachamod-setup-update-2", "something-else"] {
        fs::create_dir(base.join(n)).unwrap();
        fs::write(base.join(n).join("a.exe"), b"a").unwrap();
    }
    junction(&base.join("gachamod-setup-link"), &theirs);
    junction(&base.join("gachamod-setup-1").join("inner"), &theirs);
    sweep_in(&base, Duration::from_secs(3600));
    assert_eq!(fs::read_dir(&base).unwrap().count(), 4, "too young");
    sweep_in(&base, Duration::ZERO);
    let left: Vec<_> = fs::read_dir(&base).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(left, ["something-else"]);
    assert_eq!(fs::read(theirs.join("keep.txt")).unwrap(), b"keep");
}

#[test]
fn only_our_own_folders_are_ours() {
    let temp = std::env::temp_dir();
    assert!(ours(&temp.join("gachamod-setup-1234-run")) && ours(&real(&temp).unwrap().join("gachamod-setup-ab")));
    assert!(!ours(&temp) && !ours(&temp.join("other")) && !ours(&temp.join("sub").join("gachamod-setup-1")));
    let data = windows_dir().ancestors().last().unwrap().join("ProgramData");
    assert!(guarded(&data.join("gachamod-setup-ab")) && !guarded(&temp.join("gachamod-setup-ab")) && !guarded(&data.join("other")));
}

#[test]
fn a_program_with_another_hash_or_none_isnt_ours() {
    // SHA-256 of "abc"
    let sha = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    assert!(is_file(b"abc", Some(sha)) && is_file(b"abc", Some(&sha.to_uppercase())));
    assert!(!is_file(b"abd", Some(sha)) && !is_file(b"abc", None) && !is_file(b"abc", Some("")));
}

/// What only an administrator can try. Run it from an administrator's terminal; it installs nothing:
/// `cargo test -p gacha-trust -- --ignored as_administrator`
#[test]
#[ignore = "needs an administrator's terminal"]
fn as_administrator() {
    assert!(elevated(), "this terminal isn't an administrator's");
    let folder = Folder::new().unwrap();
    assert!(guarded(folder.path()), "{} isn't where only administrators write", folder.path().display());
    let held = folder.put("stand in.exe", &me()).unwrap();
    // started as administrator it runs; started as the player it can't write beside itself
    let d = tempfile::tempdir().unwrap();
    assert!(start(held.path(), &d.path().join("admin.txt")));
    let beside = folder.path().join("version.dll");
    let line = format!("/d /c echo evil> \"{}\"", beside.display());
    let code = start_as_user(&windows_dir().join(r"System32\cmd.exe"), &line).unwrap().wait();
    assert!(code != 0 && !beside.exists(), "a normal program can write there");
    // and what it starts as the player isn't an administrator
    let code = start_as_user(&windows_dir().join(r"System32\cmd.exe"), "/d /c exit 7").unwrap().wait();
    assert_eq!(code, 7);
    let at = folder.path().to_path_buf();
    drop(held);
    drop(folder);
    assert!(!at.exists());
}
