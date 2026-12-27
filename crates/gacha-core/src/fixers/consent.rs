//! The player's yes to a downloaded fixer. A fixer is a program a stranger made, so gachamod asks before one runs for
//! the first time (the window's question is src/screens/tools/FixerConfirm.tsx) and remembers the answer by what the
//! files hold: the SHA-256 of the program that starts and of every file it came with. A new version, or a file changed
//! since, asks again. Nothing in fixers.rs can start a fixer without the `Cleared` that `clear` gives out. The answers
//! are in `<data>/fixers/allowed.json`, outside the settings that a file from someone else can bring in. Owner: FIXES
//! area.

use super::*;
use crate::error::IoAt;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::File;
use std::process::{Child, Command};

const SAVED: &str = "allowed.json";
/// A data file written more than this many seconds after the download isn't one the fixer came with.
const PLACED: i64 = 2;

/// What a yes covers: the program that starts, by its kind ("exe") and SHA-256 (not its name, which can change between
/// downloads), and the other files it came with, by their place in its folder and SHA-256.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Contents { kind: String, program: String, with: BTreeMap<String, String> }

impl Contents {
    /// One word for all of it, for the window to hand back with the yes.
    fn print(&self) -> String {
        let mut h = Sha256::new();
        for s in [&self.kind, &self.program].into_iter().chain(self.with.iter().flat_map(|(rel, sha)| [rel, sha])) {
            h.update(s.as_bytes());
            h.update([0]);
        }
        hex::encode(h.finalize())
    }

    /// A yes to `self` covers a folder that holds `now`: the same program, nothing it came with changed or missing, and
    /// no other program or script beside it.
    fn covers(&self, now: &Contents) -> bool {
        self.kind == now.kind && self.program == now.program
            && self.with.iter().all(|(rel, sha)| now.with.get(rel) == Some(sha))
            && now.with.keys().all(|rel| self.with.contains_key(rel) || !runnable(rel))
    }
}

/// A saved yes, and the fixer it was for: a later version of that fixer says it changed, and deleting the fixer takes
/// the yes back.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Yes { tool_id: u64, source: String, tool: String, at: i64, contents: Contents }

impl Yes {
    fn is_for(&self, f: &FixerFile) -> bool {
        (self.tool_id != 0 && self.tool_id == f.tool_id) || (!self.source.is_empty() && self.source == f.source)
    }
}

fn saved_path(data_dir: &Path) -> PathBuf { data_dir.join("fixers").join(SAVED) }

/// Every yes so far. A list that can't be read counts as none, so gachamod asks again.
fn saved(data_dir: &Path) -> Vec<Yes> {
    std::fs::read_to_string(saved_path(data_dir)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn edit(data_dir: &Path, change: impl FnOnce(&mut Vec<Yes>)) -> Result<()> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let before: Vec<Yes> = crate::xxmi::read_own(&saved_path(data_dir))?;
    let mut all = before.clone();
    change(&mut all);
    if all == before { return Ok(()); }
    crate::xxmi::write_atomic(&saved_path(data_dir), &serde_json::to_vec_pretty(&all)?)
}

/// Every file in a folder. Links are followed, so a file behind one counts as what it leads to.
fn files_in(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    for e in walkdir::WalkDir::new(dir).follow_links(true) {
        let e = e.map_err(std::io::Error::from)?;
        if e.file_type().is_file() { out.push(e.into_path()); }
    }
    Ok(out)
}

/// A file's place in `dir`, with "/" between names.
fn place_in(dir: &Path, path: &Path) -> String { path.strip_prefix(dir).unwrap_or(path).to_string_lossy().replace('\\', "/") }

/// Open a file so that nothing can write to it, replace it, rename it or delete it until it's dropped. Only Windows
/// keeps others out.
fn hold(path: &Path) -> Result<File> {
    let mut open = std::fs::OpenOptions::new();
    open.read(true);
    #[cfg(windows)]
    { use std::os::windows::fs::OpenOptionsExt; open.share_mode(1); } // FILE_SHARE_READ
    let mut tries = 0;
    loop {
        match open.open(path) {
            // an antivirus can still be busy with a fresh download
            Err(e) if e.raw_os_error() == Some(32) && tries < 5 => { tries += 1; std::thread::sleep(std::time::Duration::from_millis(200)); }
            r => return r.at(path),
        }
    }
}

fn sha256_of(f: &File) -> std::io::Result<String> {
    let mut h = Sha256::new();
    std::io::copy(&mut std::io::BufReader::with_capacity(1 << 20, f), &mut h)?;
    Ok(hex::encode(h.finalize()))
}

/// Unix seconds a file was last written.
fn written(path: &Path) -> Result<i64> {
    let m = std::fs::metadata(path).at(path)?;
    Ok(m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64))
}

/// A fixer's folder as it is now, its files held open. `code` is what the program is or could load and run.
struct Folder { contents: Contents, code: Vec<File>, data: Vec<File> }

impl Folder {
    fn read(fixer: &FixerFile) -> Result<Folder> {
        let (dir, main) = (Path::new(&fixer.dir), Path::new(&fixer.main));
        if !main.is_file() { return Err(no_start(main, &fixer.tool)); }
        let kind = main.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        let mut out = Folder { contents: Contents { kind, ..Default::default() }, code: Vec::new(), data: Vec::new() };
        for path in files_in(dir)? {
            let rel = place_in(dir, &path);
            let code = path == main || runnable(&rel);
            // a log or settings the fixer keeps beside itself change with every run, so a yes isn't for them
            if !code && written(&path)? > fixer.at + PLACED { continue; }
            let held = hold(&path)?;
            let sha = sha256_of(&held).at(&path)?;
            if path == main { out.contents.program = sha; } else { out.contents.with.insert(rel, sha); }
            if code { out.code.push(held); } else { out.data.push(held); }
        }
        // a list that names a program outside the fixer's own folder
        if out.contents.program.is_empty() { return Err(gone()); }
        Ok(out)
    }
}

/// What the window asks about before a fixer runs.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Question {
    /// Stands for the files as they are now. It comes back with the yes, so a yes is never for files nobody asked about.
    pub print: String,
    /// The player said yes to this fixer before, and it's another version now or a file in it changed.
    pub changed: bool,
    /// gachamod runs as administrator, so the fixer would too.
    pub admin: bool,
    /// How this file of it went for other players, when enough of them said so (votes.rs).
    pub votes: Option<crate::votes::Votes>,
}

/// What to ask before a downloaded fixer runs. None when the player already said yes to it as it is now.
pub fn question(data_dir: &Path, game: &str, file_id: u64) -> Result<Option<Question>> {
    let fixer = fixer_of(data_dir, game, file_id)?;
    let now = Folder::read(&fixer)?.contents;
    let saved = saved(data_dir);
    if saved.iter().any(|y| y.contents.covers(&now)) { return Ok(None); }
    Ok(Some(Question { print: now.print(), changed: saved.iter().any(|y| y.is_for(&fixer)), admin: crate::devtools::self_elevated(), votes: name_of(game, &fixer).and_then(|n| crate::votes::about(&n, None)) }))
}

/// Save the player's yes to a fixer. `print` is the one `question` gave: files that changed while the question was open
/// aren't what the yes was for.
pub fn allow(data_dir: &Path, game: &str, file_id: u64, print: &str) -> Result<()> {
    let fixer = fixer_of(data_dir, game, file_id)?;
    let contents = Folder::read(&fixer)?.contents;
    if contents.print() != print { return Err(Error::AskFirst); }
    crate::logs::info(format!("the player let {} run (SHA-256 {})", fixer.tool, contents.program));
    edit(data_dir, |all| {
        all.retain(|y| y.contents != contents);
        all.push(Yes { tool_id: fixer.tool_id, source: fixer.source, tool: fixer.tool, at: crate::db::now(), contents });
    })
}

/// Take back every yes to a fixer the player deleted.
pub(super) fn forget(data_dir: &Path, fixer: &FixerFile) -> Result<()> { edit(data_dir, |all| all.retain(|y| !y.is_for(fixer))) }

/// A fixer the player said yes to, held so that what starts is what was checked. `clear` and `copy_into` are the only
/// ways to get one, and `start` the only way to run one.
pub(super) struct Cleared {
    /// The program to start.
    pub(super) main: PathBuf,
    /// The folder it's in, and what was checked there.
    dir: PathBuf,
    contents: Contents,
    /// Held until this is dropped: Windows, cmd and Python also read these while the fixer runs.
    _code: Vec<File>,
    data: Vec<File>,
}

/// A fixer, ready to start. An error (`Error::AskFirst`) when the player hasn't said yes to it as it is now.
pub(super) fn clear(data_dir: &Path, fixer: &FixerFile) -> Result<Cleared> {
    let Folder { contents, code, data } = Folder::read(fixer)?;
    if !saved(data_dir).iter().any(|y| y.contents.covers(&contents)) { return Err(Error::AskFirst); }
    Ok(Cleared { main: PathBuf::from(&fixer.main), dir: PathBuf::from(&fixer.dir), contents, _code: code, data })
}

impl Cleared {
    /// Run `cmd`, which starts this fixer.
    pub(super) fn start(&mut self, cmd: &mut Command, tool: &str) -> Result<Child> {
        // a program put beside it since the check would be loaded too
        for path in files_in(&self.dir)? {
            let rel = place_in(&self.dir, &path);
            if path != self.main && runnable(&rel) && !self.contents.with.contains_key(&rel) { return Err(Error::AskFirst); }
        }
        let child = cmd.spawn().map_err(|e| Error::detailed(Error::Invalid(format!("{tool} didn't start")), e))?;
        // it may keep its settings in a data file it came with
        self.data.clear();
        Ok(child)
    }

    /// A copy of its program in the folder `dir`, checked against the original and held the same way.
    pub(super) fn copy_into(&self, dir: &Path) -> Result<Cleared> {
        let main = dir.join(self.main.file_name().unwrap_or_default());
        std::fs::copy(&self.main, &main).at(&main)?;
        let held = hold(&main)?;
        if sha256_of(&held).at(&main)? != self.contents.program { return Err(Error::AskFirst); }
        let contents = Contents { with: BTreeMap::new(), ..self.contents.clone() };
        Ok(Cleared { main, dir: dir.to_path_buf(), contents, _code: vec![held], data: Vec::new() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// A stand-in fixer, put in place the way a download is.
    fn placed(data: &Path, tool_id: u64, file_id: u64, file: &str, body: &[u8]) -> FixerFile {
        let dl = data.join(format!("{file_id}-{file}"));
        std::fs::write(&dl, body).unwrap();
        let req = FixerRequest { tool_id, file_id, tool: format!("Fixer {tool_id}"), file: file.into(), ..Default::default() };
        place(data, "zzz", &req, &dl).unwrap()
    }

    fn zipped(files: &[(&str, &str)]) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, body) in files {
            z.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(body.as_bytes()).unwrap();
        }
        z.finish().unwrap().into_inner()
    }

    fn asked(data: &Path, f: &FixerFile) -> Option<Question> { question(data, "zzz", f.file_id).unwrap() }
    fn say_yes(data: &Path, f: &FixerFile) { allow(data, "zzz", f.file_id, &asked(data, f).unwrap().print).unwrap(); }

    /// Write a file the way a fixer does on a run long after its download.
    fn write_later(path: &Path, body: &str) {
        std::fs::write(path, body).unwrap();
        File::options().write(true).open(path).unwrap().set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(60)).unwrap();
    }

    /// A game with one mod: the shared database, the mod's folder and its id.
    #[cfg(windows)]
    fn one_mod(d: &Path, folder: &str) -> (crate::db::Shared, PathBuf, String) {
        let dir = d.join("Mods").join(folder);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("mod.ini"), "[TextureOverrideA]\nhash = 1\n").unwrap();
        let db = crate::db::Db::open(&d.join("gachamod.db")).unwrap();
        crate::games::save_paths(&db, "zzz", &crate::games::GamePaths { mods_dir: Some(d.join("Mods").to_string_lossy().into_owned()), ..Default::default() }).unwrap();
        let shared = std::sync::Arc::new(std::sync::Mutex::new(db));
        let id = crate::library::scan(&shared, "zzz").unwrap()[0].id.clone();
        (shared, dir, id)
    }

    #[cfg(windows)]
    const FIX: &[u8] = b"@echo off\r\necho fixed> fixed.txt\r\n";

    #[cfg(windows)]
    #[test]
    fn a_fixer_runs_only_after_a_yes_and_asks_again_once_it_changed() {
        let d = tempfile::tempdir().unwrap();
        let (shared, ellen, id) = one_mod(d.path(), "Ellen");
        let f = placed(d.path(), 1, 11, "fix.bat", FIX);
        let run = || run_on_mod(&shared, d.path(), "zzz", f.file_id, &id);
        let refused = |when: &str| {
            assert!(matches!(run(), Err(Error::AskFirst)), "{when}");
            assert!(!ellen.join("fixed.txt").exists(), "{when}");
        };
        refused("before the question");
        assert!(crate::backups::list(&shared.lock().unwrap(), Some("zzz"), None).unwrap().is_empty(), "nothing is copied for a run that's refused");

        let q = asked(d.path(), &f).unwrap();
        assert!(!q.changed);
        assert!(matches!(allow(d.path(), "zzz", f.file_id, "other files"), Err(Error::AskFirst)));
        refused("after a yes to other files");
        allow(d.path(), "zzz", f.file_id, &q.print).unwrap();
        assert_eq!(asked(d.path(), &f), None);
        for _ in 0..2 {
            assert_eq!(run().unwrap().changed, 1);
            std::fs::remove_file(ellen.join("fixed.txt")).unwrap();
        }

        std::fs::write(&f.main, [FIX, b"rem\r\n"].concat()).unwrap();
        refused("after its file changed");
        assert!(asked(d.path(), &f).unwrap().changed);
        say_yes(d.path(), &f);
        assert_eq!(run().unwrap().changed, 1);
    }

    #[cfg(windows)]
    #[test]
    fn a_run_over_many_mods_and_a_fixer_with_a_window_need_the_yes_too() {
        let d = tempfile::tempdir().unwrap();
        let (shared, ellen, id) = one_mod(d.path(), "Ellen");
        let mut gui = vec![0u8; 512];
        gui[..2].copy_from_slice(b"MZ");
        gui[0x3c] = 128;
        gui[128..132].copy_from_slice(b"PE\0\0");
        gui[128 + 24 + 68] = 2;
        let window = placed(d.path(), 1, 11, "gui.exe", &gui);
        let console = placed(d.path(), 2, 22, "fix.bat", FIX);
        assert!(fixer_of(d.path(), "zzz", 11).unwrap().window);
        for f in [&window, &console] {
            let ids = [id.clone()];
            assert!(matches!(run_on_mods(&shared, d.path(), "zzz", f.file_id, &ids, None), Err(Error::AskFirst)), "{}", f.file);
            assert!(matches!(run_on_mod(&shared, d.path(), "zzz", f.file_id, &id), Err(Error::AskFirst)), "{}", f.file);
        }
        assert!(crate::backups::list(&shared.lock().unwrap(), Some("zzz"), None).unwrap().is_empty());
        say_yes(d.path(), &window);
        // it gets as far as Windows, which can't run this stand-in
        assert_eq!(run_on_mods(&shared, d.path(), "zzz", 11, &[id.clone()], None).unwrap_err().kind(), "invalid");
        say_yes(d.path(), &console);
        assert_eq!(run_on_mods(&shared, d.path(), "zzz", 22, &[id], None).unwrap()[0].changed, 1);
        assert!(ellen.join("fixed.txt").exists());
    }

    #[cfg(windows)]
    #[test]
    fn a_script_runs_whatever_its_folders_are_called() {
        let d = tempfile::tempdir().unwrap();
        let (shared, ellen, id) = one_mod(d.path(), "Ellen & Jane %TEMP% ^ (v3)");
        // it only works on the folder it's in, so it runs from its own folder first and then as a copy in the mod's
        let dl = d.path().join("dl.bat");
        std::fs::write(&dl, "@if exist \"%~dp0mod.ini\" echo fixed> \"%~dp0fixed.txt\"\r\n").unwrap();
        let req = FixerRequest { tool_id: 1, file_id: 11, tool: "Fix & Go %TEMP% ^".into(), file: "fix & go.bat".into(), ..Default::default() };
        let f = place(d.path(), "zzz", &req, &dl).unwrap();
        assert!(f.main.contains("Fix & Go %TEMP% ^"));
        say_yes(d.path(), &f);
        assert_eq!(run_on_mod(&shared, d.path(), "zzz", 11, &id).unwrap().changed, 1);
        assert_eq!(std::fs::read_to_string(ellen.join("fixed.txt")).unwrap().trim(), "fixed");
        assert!(!ellen.join("fix & go.bat").exists());
    }

    #[test]
    fn a_yes_for_one_fixer_doesnt_cover_another() {
        let d = tempfile::tempdir().unwrap();
        let (a, b) = (placed(d.path(), 1, 11, "fix.bat", b"rem one"), placed(d.path(), 2, 22, "fix.bat", b"rem two"));
        say_yes(d.path(), &a);
        assert!(clear(d.path(), &a).is_ok());
        assert!(matches!(clear(d.path(), &b), Err(Error::AskFirst)));
        assert!(!asked(d.path(), &b).unwrap().changed, "it's a fixer nobody said yes to, not a changed one");
        // the same bytes as another kind of program are another program
        let c = placed(d.path(), 3, 33, "fix.py", b"rem one");
        assert!(asked(d.path(), &c).is_some());
    }

    #[test]
    fn a_yes_goes_by_what_the_files_hold() {
        let d = tempfile::tempdir().unwrap();
        let old = placed(d.path(), 1, 11, "fix_v1.bat", b"rem one");
        say_yes(d.path(), &old);
        // the same file posted again under another name and id
        let again = placed(d.path(), 1, 12, "fix (1).bat", b"rem one");
        assert_eq!(asked(d.path(), &again), None);
        let newer = placed(d.path(), 1, 13, "fix_v2.bat", b"rem two");
        assert!(asked(d.path(), &newer).unwrap().changed);
    }

    #[test]
    fn new_programs_ask_again_and_a_fixers_own_logs_dont() {
        let d = tempfile::tempdir().unwrap();
        let f = placed(d.path(), 1, 11, "fix.zip", &zipped(&[("fix.exe", "MZ"), ("lib/a.dll", "MZ"), ("table.json", "{}")]));
        let at = |rel: &str| Path::new(&f.dir).join(rel);
        say_yes(d.path(), &f);
        write_later(&at("fix.log"), "ran once");
        write_later(&at("fix.log"), "ran twice");
        assert_eq!(asked(d.path(), &f), None, "a log it writes beside itself");
        // everything it came with counts, and so does a program that wasn't there
        std::fs::write(at("lib/a.dll"), "MZ2").unwrap();
        assert!(asked(d.path(), &f).unwrap().changed);
        std::fs::write(at("lib/a.dll"), "MZ").unwrap();
        assert_eq!(asked(d.path(), &f), None, "the yes was for these files");
        write_later(&at("table.json"), "{ }");
        assert!(asked(d.path(), &f).is_some());
        say_yes(d.path(), &f);
        write_later(&at("version.dll"), "MZ");
        assert!(asked(d.path(), &f).is_some());
        std::fs::remove_file(at("version.dll")).unwrap();
        std::fs::remove_file(at("lib/a.dll")).unwrap();
        assert!(asked(d.path(), &f).is_some(), "a file it came with is gone");
    }

    #[test]
    fn a_copy_from_an_older_gachamod_asks_once() {
        let d = tempfile::tempdir().unwrap();
        // the folder and list as an older gachamod left them, with a log from its runs
        let dir = d.path().join("fixers").join("zzz").join("ZZZ Mod Fixer").join("fix");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("fix.exe"), "MZ").unwrap();
        write_later(&dir.join("fix.log"), "ran");
        let list = serde_json::json!([{ "toolId": 0, "fileId": 7, "tool": "ZZZ Mod Fixer", "file": "fix.exe", "dir": dir, "main": dir.join("fix.exe"),
            "at": crate::db::now(), "source": "https://github.com/Vonksdesu/ZZZ-Mod-Fixer" }]);
        std::fs::write(d.path().join("fixers").join("zzz").join(LIST), list.to_string()).unwrap();
        let f = fixer_of(d.path(), "zzz", 7).unwrap();
        assert!(!asked(d.path(), &f).unwrap().changed);
        say_yes(d.path(), &f);
        write_later(&dir.join("fix.log"), "ran again");
        assert_eq!(asked(d.path(), &f), None);
        // a broken list of answers is no answer
        std::fs::write(saved_path(d.path()), "[{").unwrap();
        assert!(asked(d.path(), &f).is_some());
    }

    #[test]
    fn deleting_a_fixer_takes_the_yes_back() {
        let d = tempfile::tempdir().unwrap();
        let (a, b) = (placed(d.path(), 1, 11, "fix.bat", b"rem one"), placed(d.path(), 2, 22, "fix.bat", b"rem two"));
        say_yes(d.path(), &a);
        say_yes(d.path(), &b);
        remove(d.path(), "zzz", 11).unwrap();
        assert!(asked(d.path(), &placed(d.path(), 1, 11, "fix.bat", b"rem one")).is_some());
        assert_eq!(asked(d.path(), &b), None, "the other fixer keeps its yes");
    }

    #[test]
    fn a_fixer_that_cant_start_is_an_error_not_a_question() {
        let d = tempfile::tempdir().unwrap();
        let f = placed(d.path(), 1, 11, "fix.zip", &zipped(&[("a.exe", "MZ"), ("b.exe", "MZ")]));
        assert!(question(d.path(), "zzz", 11).unwrap_err().to_string().contains("more than one program"));
        // a list edited to start a program somewhere else
        let outside = d.path().join("other.exe");
        std::fs::write(&outside, "MZ").unwrap();
        assert!(matches!(clear(d.path(), &FixerFile { main: outside.to_string_lossy().into_owned(), ..f }), Err(Error::Invalid(_))));
    }

    #[cfg(windows)]
    #[test]
    fn a_checked_fixer_cant_change_before_it_starts() {
        let d = tempfile::tempdir().unwrap();
        let f = placed(d.path(), 1, 11, "fix.zip", &zipped(&[("fix.bat", "@exit"), ("table.json", "{}")]));
        say_yes(d.path(), &f);
        let (main, table) = (PathBuf::from(&f.main), Path::new(&f.dir).join("table.json"));
        let mut held = clear(d.path(), &f).unwrap();
        for file in [&main, &table] {
            assert!(std::fs::write(file, "other").is_err());
            assert!(std::fs::remove_file(file).is_err());
            assert!(std::fs::rename(file, d.path().join("away")).is_err());
        }
        assert!(std::fs::rename(&f.dir, d.path().join("away")).is_err());
        // the program can still be read and started; once it runs, only its data is let go
        let mut run = || held.start(Command::new("cmd").arg("/C").arg(&main), "Fix");
        assert!(run().unwrap().wait().unwrap().success());
        std::fs::write(&table, "its own settings").unwrap();
        assert!(std::fs::write(&main, "other").is_err());
        // a program put beside it since the check
        let planted = Path::new(&f.dir).join("version.dll");
        std::fs::write(&planted, "MZ").unwrap();
        assert!(matches!(run(), Err(Error::AskFirst)));
        drop(held);
        std::fs::write(&main, "other").unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn a_program_starts_from_the_file_that_is_held() {
        // Windows' own hostname.exe stands in for a console fixer: it prints this PC's name and changes nothing
        let d = tempfile::tempdir().unwrap();
        let exe = Path::new(&std::env::var_os("SystemRoot").unwrap()).join("System32").join("hostname.exe");
        let f = placed(d.path(), 1, 11, "fix.exe", &std::fs::read(exe).unwrap());
        say_yes(d.path(), &f);
        let ellen = d.path().join("Ellen");
        std::fs::create_dir_all(&ellen).unwrap();
        let mut held = clear(d.path(), &f).unwrap();
        let ran = launch(&mut held, &ellen, &[], "Fix").unwrap();
        assert!(!ran.window && !ran.stopped);
        assert!(ran.output.eq_ignore_ascii_case(&std::env::var("COMPUTERNAME").unwrap()), "{}", ran.output);
        let ran = launch(&mut held.copy_into(&ellen).unwrap(), &ellen, &[], "Fix").unwrap();
        assert!(ran.output.eq_ignore_ascii_case(&std::env::var("COMPUTERNAME").unwrap()), "{}", ran.output);
    }

    #[cfg(windows)]
    #[test]
    fn the_copy_in_a_mods_folder_is_the_program_that_was_allowed() {
        let d = tempfile::tempdir().unwrap();
        let f = placed(d.path(), 1, 11, "fix.bat", b"@exit");
        say_yes(d.path(), &f);
        let ellen = d.path().join("Ellen");
        std::fs::create_dir_all(&ellen).unwrap();
        let held = clear(d.path(), &f).unwrap();
        let mut copy = held.copy_into(&ellen).unwrap();
        assert_eq!(copy.main, ellen.join("fix.bat"));
        assert!(std::fs::write(&copy.main, "other").is_err());
        let cmd = |main: &Path| { let mut c = Command::new("cmd"); c.arg("/C").arg(main); c };
        assert!(copy.start(&mut cmd(&ellen.join("fix.bat")), "Fix").unwrap().wait().unwrap().success());
        // never beside a program the mod ships
        std::fs::write(ellen.join("version.dll"), "MZ").unwrap();
        assert!(matches!(copy.start(&mut cmd(&ellen.join("fix.bat")), "Fix"), Err(Error::AskFirst)));
    }
}
