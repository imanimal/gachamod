use crate::{elevated, wide, windows_dir, Held};
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Setup clears out folders by this name a day later, whichever version made them.
const PREFIX: &str = "gachamod-setup-";
const DAY: Duration = Duration::from_secs(24 * 3600);
const FILE_SHARE_READ_WRITE: u32 = 3;
const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;

/// Owned by administrators, or the player's other programs could change the rules below.
const OWNER: &str = "O:BA";
/// Windows and administrators may do everything; everybody else, a file's owner included, may read and start it.
/// Nothing is taken over from the folder around it.
pub(crate) const RULES: &str = "D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;OW)(A;OICI;0x1200a9;;;BU)";

/// A new, empty folder with a random name. It goes with everything in it when this is dropped, unless `keep`.
#[derive(Debug)]
pub struct Folder {
    path: PathBuf,
    /// Held open so that nobody can rename or delete the folder.
    open: Option<File>,
    kept: bool,
}

impl Folder {
    /// For a program that is about to start. As administrator only administrators can write to it; on a PC where such a
    /// folder can't be made, it's one in %TEMP%, held open like the files in it.
    pub fn new() -> io::Result<Folder> {
        if !elevated() { return Folder::in_temp(); }
        let rules = format!("{OWNER}{RULES}");
        guarded_bases().iter().find_map(|base| Folder::make(base, Some(&rules)).ok()).map_or_else(Folder::in_temp, Ok)
    }

    /// In %TEMP%, for files that no program starts from.
    pub fn in_temp() -> io::Result<Folder> {
        let temp = std::env::temp_dir();
        std::fs::create_dir_all(&temp)?;
        if elevated() { Folder::make(&real(&temp)?, None) } else { Folder::make(&temp, None) }
    }

    /// `rules`: who may do what in it, in Windows' own notation (SDDL). None: the same as in the folder around it.
    pub(crate) fn make(base: &Path, rules: Option<&str>) -> io::Result<Folder> {
        let mut random = [0u8; 16];
        getrandom::fill(&mut random).map_err(|e| io::Error::other(e.to_string()))?;
        Folder::make_at(base.join(format!("{PREFIX}{}", hex::encode(random))), rules)
    }

    /// Only when nothing is there yet: a folder or junction somebody put there fails.
    pub(crate) fn make_at(path: PathBuf, rules: Option<&str>) -> io::Result<Folder> {
        match rules { Some(r) => create_with(&path, r)?, None => std::fs::create_dir(&path)? }
        let mut folder = Folder { path, open: None, kept: false };
        folder.open = Some(OpenOptions::new().read(true).share_mode(FILE_SHARE_READ_WRITE)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT).open(&folder.path)?);
        // a junction on the way could lead somewhere else later. While the folder is held, no part of its real path can change
        if elevated() && real(&folder.path)? != folder.path { return Err(io::ErrorKind::InvalidInput.into()); }
        Ok(folder)
    }

    /// Save a program or a file for it here, held from then on.
    pub fn put(&self, name: &str, bytes: &[u8]) -> io::Result<Held> {
        let path = self.path.join(name);
        OpenOptions::new().write(true).create_new(true).share_mode(0).open(&path)?.write_all(bytes)?;
        Held::open_same(&path, bytes)
    }

    pub fn path(&self) -> &Path { &self.path }

    /// Leave the folder for the program that was started from it, which clears it away.
    pub fn keep(mut self) -> PathBuf {
        self.kept = true;
        std::mem::take(&mut self.path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        self.open = None;
        if self.kept { return; }
        // Windows can need a moment after a program from here has ended. What still stays is for `sweep`
        for _ in 0..5 {
            if std::fs::remove_dir_all(&self.path).is_ok() || !self.path.exists() { return; }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

/// Where only administrators can touch a folder that an administrator made. Not from %ProgramData%, which a player's own
/// environment can change.
fn guarded_bases() -> Vec<PathBuf> {
    let windows = windows_dir();
    let data = windows.ancestors().last().map(|drive| drive.join("ProgramData"));
    data.into_iter().chain([windows.join("Temp")]).filter_map(|b| real(&b).ok()).collect()
}

/// The path without junctions or links, written the plain way (`C:\...`): NSIS can't read `\\?\C:\...`.
pub(crate) fn real(path: &Path) -> io::Result<PathBuf> {
    let full = std::fs::canonicalize(path)?;
    let plain = full.to_str().and_then(|s| s.strip_prefix(r"\\?\")).filter(|s| s.as_bytes().get(1) == Some(&b':')).map(PathBuf::from);
    Ok(plain.unwrap_or(full))
}

/// A folder that's there, by its real path, held open: until the file is dropped no part of that path can be renamed, deleted
/// or led somewhere else. For deleting in a folder other programs can write to.
pub fn hold_folder(path: &Path) -> io::Result<(PathBuf, File)> {
    let at = real(path)?;
    let open = OpenOptions::new().read(true).share_mode(FILE_SHARE_READ_WRITE).custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT).open(&at)?;
    if real(&at)? != at { return Err(io::ErrorKind::InvalidInput.into()); }
    Ok((at, open))
}

fn create_with(path: &Path, rules: &str) -> io::Result<()> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
    use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
    use windows_sys::Win32::Storage::FileSystem::CreateDirectoryW;
    let (path, rules) = (wide(path), wide(rules));
    let mut descriptor = std::ptr::null_mut();
    // SAFETY: the strings are NUL-ended and outlive the calls; Windows makes the descriptor, which is freed once.
    unsafe {
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(rules.as_ptr(), SDDL_REVISION_1, &mut descriptor, std::ptr::null_mut()) == 0 {
            return Err(io::Error::last_os_error());
        }
        let with = SECURITY_ATTRIBUTES { nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: descriptor, bInheritHandle: 0 };
        let made = if CreateDirectoryW(path.as_ptr(), &with) != 0 { Ok(()) } else { Err(io::Error::last_os_error()) };
        LocalFree(descriptor);
        made
    }
}

fn named_ours(path: &Path) -> bool { path.file_name().is_some_and(|n| n.to_string_lossy().starts_with(PREFIX)) }

/// A folder this module made where only administrators can write.
pub fn guarded(dir: &Path) -> bool { named_ours(dir) && dir.parent().is_some_and(|p| guarded_bases().iter().any(|b| b == p)) }

/// A folder this module or an older version made.
pub fn ours(dir: &Path) -> bool {
    let temp = std::env::temp_dir();
    guarded(dir) || named_ours(dir) && dir.parent().is_some_and(|p| p == temp || real(&temp).is_ok_and(|t| t == p) || temp.canonicalize().is_ok_and(|t| t == p))
}

/// Remove folders older than a day that an earlier run couldn't (a crash, a PC turned off).
pub fn sweep() {
    sweep_in(&std::env::temp_dir(), DAY);
    if elevated() { for base in guarded_bases() { sweep_in(&base, DAY); } }
}

/// The standard library's delete takes out a junction itself and never what it leads to, also when it's swapped meanwhile.
pub(crate) fn sweep_in(base: &Path, age: Duration) {
    let Ok(all) = std::fs::read_dir(base) else { return };
    for e in all.flatten().filter(|e| named_ours(&e.path())) {
        let old = e.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok()).is_some_and(|a| a >= age);
        if old { let _ = std::fs::remove_dir_all(e.path()); }
    }
}
