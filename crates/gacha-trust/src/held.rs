use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

const FILE_SHARE_READ: u32 = 1;
const ERROR_SHARING_VIOLATION: i32 = 32;

/// A file that nobody can write to, replace, rename or delete until this is dropped. Its folder can't be renamed either.
/// Others can read it and Windows can start it.
#[derive(Debug)]
pub struct Held { file: File, path: PathBuf }

impl Held {
    pub fn open(path: &Path) -> io::Result<Held> {
        let mut tries = 0;
        loop {
            match OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(path) {
                Ok(file) => return Ok(Held { file, path: path.to_path_buf() }),
                // an antivirus can still be busy with a new file
                Err(e) if e.raw_os_error() == Some(ERROR_SHARING_VIOLATION) && tries < 25 => tries += 1,
                Err(e) => return Err(e),
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    /// Hold a file that was just written, and make sure it's still what was written.
    pub(crate) fn open_same(path: &Path, bytes: &[u8]) -> io::Result<Held> {
        let held = Held::open(path)?;
        if held.read()? != bytes { return Err(io::ErrorKind::InvalidData.into()); }
        Ok(held)
    }

    /// What's in the held file. Check this, never a second read by its path.
    pub fn read(&self) -> io::Result<Vec<u8>> {
        let mut file = &self.file;
        file.seek(SeekFrom::Start(0))?;
        let mut out = Vec::with_capacity(file.metadata()?.len() as usize);
        file.read_to_end(&mut out)?;
        Ok(out)
    }

    pub fn path(&self) -> &Path { &self.path }
    /// The open file. It holds as long as it's open.
    pub fn into_file(self) -> File { self.file }
}
