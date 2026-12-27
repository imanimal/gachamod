//! The installer inside the downloaded setup. scripts/build-installer.mjs appends the NSIS installer that `tauri
//! build` makes to a copy of this exe, then a short JSON note, then a trailer:
//!   [NSIS installer][meta JSON][meta length: u64 LE][installer length: u64 LE]["GMSETUP1"]
//! The copy installed next to gachamod (setup.exe) has none.
use gacha_trust::Held;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::sync::Arc;

const MAGIC: &[u8; 8] = b"GMSETUP1";

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Meta {
    /// The gachamod version the installer installs.
    pub version: String,
    /// The size of gachamod.exe, for the progress bar.
    #[serde(default)]
    pub app_size: u64,
}

#[derive(Clone, Debug)]
pub struct Payload {
    exe: Arc<File>,
    offset: u64,
    len: u64,
    pub meta: Meta,
}

/// This setup's own file, held from the start of the run so that what's read out of it later is what's in it now. When it
/// can't be held (another program keeps it open), only a setup that isn't running as administrator goes on.
pub fn own_exe() -> Option<Arc<File>> {
    let exe = std::env::current_exe().ok()?;
    let file = match Held::open(&exe) {
        Ok(held) => held.into_file(),
        Err(_) if !gacha_trust::elevated() => File::open(&exe).ok()?,
        Err(_) => return None,
    };
    Some(Arc::new(file))
}

/// The installer appended to this exe, if there is one.
pub fn find(exe: &Arc<File>) -> Option<Payload> {
    let mut f = &**exe;
    let size = f.metadata().ok()?.len();
    if size < 24 { return None; }
    f.seek(SeekFrom::End(-24)).ok()?;
    let mut tail = [0u8; 24];
    f.read_exact(&mut tail).ok()?;
    if &tail[16..] != MAGIC { return None; }
    let meta_len = u64::from_le_bytes(tail[0..8].try_into().ok()?);
    let len = u64::from_le_bytes(tail[8..16].try_into().ok()?);
    let meta_at = size.checked_sub(24)?.checked_sub(meta_len)?;
    let offset = meta_at.checked_sub(len)?;
    if meta_len > 64 * 1024 { return None; }
    f.seek(SeekFrom::Start(meta_at)).ok()?;
    let mut m = vec![0; meta_len as usize];
    f.read_exact(&mut m).ok()?;
    let meta = serde_json::from_slice(&m).ok()?;
    Some(Payload { exe: exe.clone(), offset, len, meta })
}

impl Payload {
    /// The NSIS installer.
    pub fn installer(&self) -> io::Result<Vec<u8>> {
        let mut f = &*self.exe;
        f.seek(SeekFrom::Start(self.offset))?;
        let mut out = Vec::with_capacity(self.len as usize);
        let n = f.take(self.len).read_to_end(&mut out)? as u64;
        if n != self.len { return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "the installer inside setup is cut short")); }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A download the way scripts/build-installer.mjs puts it together.
    fn download(nsis: &[u8], says: u64) -> Arc<File> {
        let meta = br#"{"version":"1.2.3","appSize":42}"#;
        let all = [b"MZ setup".as_slice(), nsis, meta, &(meta.len() as u64).to_le_bytes(), &says.to_le_bytes(), MAGIC].concat();
        let mut f = tempfile::tempfile().unwrap();
        io::Write::write_all(&mut f, &all).unwrap();
        Arc::new(f)
    }

    #[test]
    fn the_installer_inside_comes_out_as_it_went_in() {
        let p = find(&download(b"MZ nsis", 7)).unwrap();
        assert_eq!((p.meta.version.as_str(), p.meta.app_size), ("1.2.3", 42));
        for _ in 0..2 { assert_eq!(p.installer().unwrap(), b"MZ nsis"); }
        assert!(find(&download(b"MZ nsis", 999)).is_none());
        // the setup.exe next to gachamod has none
        assert!(own_exe().is_some_and(|me| find(&me).is_none()));
    }
}
