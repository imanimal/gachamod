//! gachamod's files in its folder. The folder can be one the player shares with a game or their downloads, so a file called
//! setup.exe or uninstall.exe says nothing about whose it is: gachamod's programs name it as their product (Windows shows that
//! under Properties, Details), and its icon is the one below. hooks.nsh goes by the same (`IsOurs`).
use crate::sys::APP_EXE;
use std::path::{Path, PathBuf};

const ICON: &[u8] = include_bytes!("../../src-tauri/icons/quickstart.ico");
const NAME: &str = "gachamod";

/// gachamod made this file.
pub fn ours(file: &Path) -> bool {
    let Ok(b) = std::fs::read(file) else { return false };
    if file.extension().is_some_and(|e| e.eq_ignore_ascii_case("ico")) { return b == ICON; }
    names_gachamod(&b)
}

/// How Windows keeps a program's version info: the key, a zero, and the value on the next multiple of four.
fn names_gachamod(program: &[u8]) -> bool {
    let mark: Vec<u8> = format!("ProductName\0\0{NAME}").encode_utf16().flat_map(u16::to_le_bytes).collect();
    program.windows(mark.len()).any(|w| w == mark)
}

/// Delete these files in gachamod's folder, the ones that are gachamod's, and the folder once nothing is left in it.
pub fn clear(dir: &Path, names: &[&str]) {
    for f in names.iter().map(|n| dir.join(n)).filter(|f| ours(f)) { let _ = std::fs::remove_file(f); }
    let _ = std::fs::remove_dir(dir);
}

/// Where gachamod goes when the player picks `picked`: into a folder of its own, so that nothing of theirs is in its way.
/// The picked folder itself only when it's empty, already gachamod's by its name, or has a gachamod.exe.
pub fn install_dir(picked: &Path) -> PathBuf {
    let mut at = picked.to_path_buf();
    while !fits(&at) { at.push(NAME); }
    at
}

fn fits(dir: &Path) -> bool {
    let empty = match std::fs::read_dir(dir) { Ok(mut d) => d.next().is_none(), Err(e) => e.kind() == std::io::ErrorKind::NotFound };
    // another program's: the installer would write over them
    let theirs = || ["uninstall.exe", "setup.exe"].iter().map(|n| dir.join(n)).any(|f| f.exists() && !ours(&f));
    let named = dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case(NAME));
    dir.parent().is_some() && (empty || (named || dir.join(APP_EXE).is_file()) && !theirs())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::fs;

    /// A program with its product's name where Windows keeps it.
    pub(crate) fn program(product: &str) -> Vec<u8> {
        let info: Vec<u8> = format!("ProductName\0\0{product}\0").encode_utf16().flat_map(u16::to_le_bytes).collect();
        [b"MZ program".as_slice(), &info, b"the rest"].concat()
    }

    #[test]
    fn a_picked_folder_with_other_things_in_it_isnt_used_itself() {
        let d = tempfile::tempdir().unwrap();
        let at = |n: &str| d.path().join(n);
        for n in ["Downloads", "A Game", "Empty", "Before", "gachamod", "GachaMod games", "Taken/gachamod"] { fs::create_dir_all(at(n)).unwrap(); }
        for (f, b) in [("Downloads/setup.exe", program("Some driver")), ("A Game/uninstall.exe", b"MZ".to_vec()), ("A Game/Game.exe", b"MZ".to_vec()), ("GachaMod games/a.txt", b"a".to_vec()),
            ("Before/gachamod.exe", program(NAME)), ("Before/uninstall.exe", program(NAME)), ("Before/setup.exe", program("gachamod setup")), ("Before/Game.exe", b"MZ".to_vec()),
            ("gachamod/notes.txt", b"a".to_vec()), ("Taken/gachamod/setup.exe", program("Some game"))] { fs::write(at(f), b).unwrap(); }
        for (picked, goes) in [("Downloads", "Downloads/gachamod"), ("A Game", "A Game/gachamod"), ("GachaMod games", "GachaMod games/gachamod"),
            ("Empty", "Empty"), ("Not there yet", "Not there yet"), ("gachamod", "gachamod"), ("Before", "Before"), ("Taken/gachamod", "Taken/gachamod/gachamod"), ("Taken", "Taken/gachamod/gachamod")] {
            let got = install_dir(&at(picked));
            assert_eq!(got, at(goes).components().collect::<PathBuf>(), "{picked}");
            assert_eq!(install_dir(&got), got, "setup asks once for the page and once for the press");
        }
        let drive = d.path().ancestors().last().unwrap();
        assert_eq!(install_dir(drive), drive.join("gachamod"), "never a drive itself");
    }

    #[test]
    fn only_gachamods_own_files_are_deleted() {
        let d = tempfile::tempdir().unwrap();
        let names = ["uninstall.exe", "setup.exe", "gachamod.exe", "gachamod-cli.exe", "quickstart.ico"];
        // a game's folder gachamod was installed into, and the game has put its own two back since
        for (f, b) in [("uninstall.exe", program("A Game")), ("setup.exe", b"MZ no info".to_vec()), ("gachamod.exe", program(NAME)), ("gachamod-cli.exe", program(NAME)), ("quickstart.ico", ICON.to_vec()), ("Game.exe", b"MZ".to_vec())] { fs::write(d.path().join(f), b).unwrap(); }
        clear(d.path(), &names);
        let mut left: Vec<_> = fs::read_dir(d.path()).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        left.sort();
        assert_eq!(left, ["Game.exe", "setup.exe", "uninstall.exe"]);
        // a folder of its own goes whole
        let own = d.path().join("gachamod");
        fs::create_dir(&own).unwrap();
        for (f, b) in [("uninstall.exe", program(NAME)), ("setup.exe", program("gachamod setup")), ("quickstart.ico", ICON.to_vec())] { fs::write(own.join(f), b).unwrap(); }
        clear(&own, &names);
        assert!(!own.exists());
    }
}
