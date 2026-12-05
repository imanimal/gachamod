//! Archive listing and extraction: .zip (zip), .7z (sevenz-rust2) and .rar (unrar, the bundled UnRAR source).
//! Every entry path is checked before anything is written: no absolute paths, drive letters or `..`, so an archive
//! cannot write outside its staging folder. Links and devices are skipped; only regular files are extracted.

use crate::error::{Error, Result};
use std::fs::{self, File};
use std::io;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format { Zip, SevenZ, Rar }

/// By content first (magic bytes), then by extension.
pub fn detect(path: &Path) -> Result<Format> {
    let mut head = [0u8; 8];
    let n = io::Read::read(&mut File::open(path)?, &mut head)?;
    let h = &head[..n];
    if h.starts_with(b"PK\x03\x04") || h.starts_with(b"PK\x05\x06") { return Ok(Format::Zip); }
    if h.starts_with(&[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C]) { return Ok(Format::SevenZ); }
    if h.starts_with(b"Rar!\x1a\x07") { return Ok(Format::Rar); }
    match path.extension().and_then(|e| e.to_str()).map(str::to_lowercase).as_deref() {
        Some("zip") => Ok(Format::Zip),
        Some("7z") => Ok(Format::SevenZ),
        Some("rar") => Ok(Format::Rar),
        _ => Err(Error::Archive("Not a .zip, .7z or .rar archive".into())),
    }
}

/// A relative path that stays inside its base, with forward slashes; None for anything unsafe.
pub fn safe_relative(name: &str) -> Option<PathBuf> {
    let name = name.replace('\\', "/");
    if name.starts_with('/') || name.contains('\0') { return None; }
    let mut out = PathBuf::new();
    for c in Path::new(&name).components() {
        match c {
            Component::Normal(p) => {
                let s = p.to_string_lossy();
                // a drive letter or alternate data stream (C:, file:stream) has no place in an archive path
                if s.contains(':') { return None; }
                out.push(p);
            }
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

/// How a damaged archive's error starts, so a caller can tell it from others (and fetch the file again).
pub const DAMAGED: &str = "The archive is damaged or incomplete";

/// What a reader's error means for the player: the file is broken or cut short (a download that stopped early).
fn damaged(e: impl std::fmt::Display) -> Error { Error::Archive(format!("{DAMAGED} ({e}). Download it again")) }

/// An error from writing the extracted files (not from reading the archive).
fn writing(e: &io::Error) -> bool {
    use io::ErrorKind as K;
    matches!(e.kind(), K::StorageFull | K::QuotaExceeded | K::PermissionDenied | K::InvalidFilename) || matches!(e.raw_os_error(), Some(32 | 33))
}

fn rel_string(p: &Path) -> String { p.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/") }

/// The entry names of a zip as the author's PC wrote them. Windows' own zip on a Chinese, Japanese or Korean PC
/// stores names in that PC's code page without saying so, and they'd read as DOS text ("头发" as "═╖╖ó"). When
/// every such name reads cleanly in one of those code pages, that one is used for all of them.
fn zip_names<R: io::Read + io::Seek>(z: &mut zip::ZipArchive<R>) -> Result<Vec<String>> {
    let mut names = Vec::with_capacity(z.len());
    let mut legacy: Vec<(usize, Vec<u8>)> = Vec::new();
    for i in 0..z.len() {
        let f = z.by_index_raw(i).map_err(zip_error)?;
        let (raw, name) = (f.name_raw(), f.name().to_string());
        // plain ASCII, or a name from the zip's own Unicode field (CJK that DOS text can't make)
        if raw.is_ascii() || name.chars().any(|c| c > '\u{2fff}') { names.push(name); continue; }
        match std::str::from_utf8(raw) {
            Ok(s) => names.push(s.to_string()),
            Err(_) => { legacy.push((i, raw.to_vec())); names.push(name); }
        }
    }
    if let Some(enc) = legacy_encoding(&legacy) {
        for (i, raw) in &legacy {
            if let Some(s) = enc.decode_without_bom_handling_and_without_replacement(raw) { names[*i] = s.into_owned(); }
        }
    }
    Ok(names)
}

/// The code page every one of `names` reads cleanly in. Japanese names nearly always have kana, and Chinese names
/// read as Shift_JIS turn into half-width katakana, so Shift_JIS wins only with kana and none of those. GBK comes
/// before EUC-KR, since mods made on Chinese PCs are far more common.
fn legacy_encoding(names: &[(usize, Vec<u8>)]) -> Option<&'static encoding_rs::Encoding> {
    use encoding_rs::{EUC_KR, GBK, SHIFT_JIS};
    if names.is_empty() { return None; }
    let clean = |e: &'static encoding_rs::Encoding| -> Option<Vec<String>> {
        names.iter().map(|(_, r)| e.decode_without_bom_handling_and_without_replacement(r).map(|s| s.into_owned())).collect()
    };
    if let Some(all) = clean(SHIFT_JIS) {
        let has = |lo: char, hi: char| all.iter().any(|s| s.chars().any(|c| (lo..=hi).contains(&c)));
        if has('\u{3040}', '\u{30ff}') && !has('\u{ff61}', '\u{ff9f}') { return Some(SHIFT_JIS); }
    }
    [GBK, EUC_KR].into_iter().find(|e| clean(e).is_some())
}

/// The file paths in an archive (directories left out), without extracting.
pub fn list(path: &Path) -> Result<Vec<String>> {
    let mut out = Vec::new();
    match detect(path)? {
        Format::Zip => {
            let mut z = zip::ZipArchive::new(File::open(path)?).map_err(zip_error)?;
            let names = zip_names(&mut z)?;
            for (i, name) in names.iter().enumerate() {
                let f = z.by_index_raw(i).map_err(zip_error)?;
                if f.is_file() { if let Some(p) = safe_relative(name) { out.push(rel_string(&p)); } }
            }
        }
        Format::SevenZ => {
            let a = sevenz_rust2::Archive::open(path).map_err(sevenz_error)?;
            for e in &a.files {
                if !e.is_directory() { if let Some(p) = safe_relative(e.name()) { out.push(rel_string(&p)); } }
            }
        }
        Format::Rar => {
            let arch = unrar::Archive::new(path).open_for_listing().map_err(rar_error)?;
            for e in arch {
                let e = e.map_err(rar_error)?;
                if e.is_file() { if let Some(p) = safe_relative(&e.filename.to_string_lossy()) { out.push(rel_string(&p)); } }
            }
        }
    }
    Ok(out)
}

/// Extract every regular file into `dest` (created if needed). Returns the relative paths written.
pub fn extract(path: &Path, dest: &Path) -> Result<Vec<String>> { extract_with(path, dest, &mut |_| {}) }

/// `extract`, telling `written` the size of each file once it is out.
pub fn extract_with(path: &Path, dest: &Path, written_bytes: &mut dyn FnMut(u64)) -> Result<Vec<String>> {
    fs::create_dir_all(dest)?;
    let mut written = Vec::new();
    let target = |rel: &Path| -> Result<PathBuf> {
        let t = dest.join(rel);
        if let Some(parent) = t.parent() { fs::create_dir_all(parent)?; }
        Ok(t)
    };
    match detect(path)? {
        Format::Zip => {
            let mut z = zip::ZipArchive::new(File::open(path)?).map_err(damaged)?;
            for i in 0..z.len() {
                let mut f = z.by_index(i).map_err(damaged)?;
                if !f.is_file() { continue; }
                let Some(rel) = safe_relative(f.name()) else { continue };
                let mut out = File::create(target(&rel)?)?;
                let n = io::copy(&mut f, &mut out).map_err(|e| if !writing(&e) && matches!(e.kind(), io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof) { damaged(e) } else { e.into() })?;
                written_bytes(n);
                written.push(rel_string(&rel));
            }
        }
        Format::SevenZ => {
            let mut r = sevenz_rust2::ArchiveReader::open(path, sevenz_rust2::Password::empty()).map_err(damaged)?;
            let mut err: Option<Error> = None;
            r.for_each_entries(|entry, reader| {
                // an entry without a stream is an empty file: it is written like any other (the reader is empty)
                if entry.is_directory() { return Ok(true); }
                let Some(rel) = safe_relative(entry.name()) else {
                    // solid archives must still be read through
                    io::copy(reader, &mut io::sink())?;
                    return Ok(true);
                };
                match target(&rel).and_then(|t| File::create(t).map_err(Error::from)) {
                    Ok(mut out) => match io::copy(reader, &mut out) {
                        Ok(n) => { written_bytes(n); written.push(rel_string(&rel)); Ok(true) }
                        // a full drive is not a damaged archive
                        Err(e) if writing(&e) => { err = Some(e.into()); Ok(false) }
                        Err(e) => Err(e.into()),
                    },
                    Err(e) => { err = Some(e); Ok(false) }
                }
            }).map_err(damaged)?;
            if let Some(e) = err { return Err(e); }
        }
        Format::Rar => {
            let mut arch = unrar::Archive::new(path).open_for_processing().map_err(damaged)?;
            while let Some(header) = arch.read_header().map_err(damaged)? {
                let entry = header.entry();
                let rel = entry.is_file().then(|| safe_relative(&entry.filename.to_string_lossy())).flatten();
                // read the entry and write it ourselves, as for zip and 7z: UnRAR's own extraction would follow
                // symlink, hardlink and file-copy entries, which can point outside the folder
                arch = match rel {
                    Some(rel) => {
                        let t = target(&rel)?;
                        let (data, next) = header.read().map_err(damaged)?;
                        std::fs::write(&t, &data)?;
                        written_bytes(data.len() as u64);
                        written.push(rel_string(&rel));
                        next
                    }
                    None => header.skip().map_err(damaged)?,
                };
            }
        }
    }
    Ok(written)
}

/// MD5 of a file, as Nexus uses for file hashes. Hex, lower case.
pub fn md5_file(path: &Path) -> Result<String> {
    use md5::{Digest, Md5};
    let mut h = Md5::new();
    let mut f = File::open(path)?;
    io::copy(&mut f, &mut h)?;
    Ok(hex::encode(h.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn unsafe_paths_are_refused() {
        assert_eq!(safe_relative("a/b.archive"), Some(PathBuf::from("a/b.archive")));
        assert_eq!(safe_relative("a\\b\\c.reds").map(|p| rel_string(&p)), Some("a/b/c.reds".into()));
        assert_eq!(safe_relative("./x"), Some(PathBuf::from("x")));
        for bad in ["../x", "a/../../x", "/etc/passwd", "C:/Windows/x", "C:\\x", "a/file:stream", ""] {
            assert!(safe_relative(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn zip_roundtrip_skips_traversal() {
        let dir = tempfile::tempdir().unwrap();
        let zp = dir.path().join("m.zip");
        {
            let mut z = zip::ZipWriter::new(File::create(&zp).unwrap());
            let o = zip::write::SimpleFileOptions::default();
            z.add_directory("MyMod/", o).unwrap();
            z.start_file("MyMod/archive/pc/mod/a.archive", o).unwrap();
            z.write_all(b"hello").unwrap();
            z.start_file("../evil.txt", o).unwrap();
            z.write_all(b"no").unwrap();
            z.finish().unwrap();
        }
        assert_eq!(list(&zp).unwrap(), ["MyMod/archive/pc/mod/a.archive"]);
        let out = dir.path().join("out");
        assert_eq!(extract(&zp, &out).unwrap(), ["MyMod/archive/pc/mod/a.archive"]);
        assert_eq!(fs::read(out.join("MyMod/archive/pc/mod/a.archive")).unwrap(), b"hello");
        assert!(!dir.path().join("evil.txt").exists());
        assert_eq!(md5_file(&out.join("MyMod/archive/pc/mod/a.archive")).unwrap(), "5d41402abc4b2a76b9719d911017c592");
    }

    #[test]
    fn sevenz_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("src");
        fs::create_dir_all(src.join("r6/scripts/X")).unwrap();
        fs::write(src.join("r6/scripts/X/a.reds"), b"func x() {}").unwrap();
        let p = dir.path().join("m.7z");
        sevenz_rust2::compress_to_path(&src, &p).unwrap();
        assert_eq!(detect(&p).unwrap(), Format::SevenZ);
        assert_eq!(list(&p).unwrap(), ["r6/scripts/X/a.reds"]);
        let out = dir.path().join("out");
        extract(&p, &out).unwrap();
        assert_eq!(fs::read(out.join("r6/scripts/X/a.reds")).unwrap(), b"func x() {}");
    }

    #[test]
    fn a_password_is_not_damage() {
        use zip::unstable::write::FileOptionsExt;
        let dir = tempfile::tempdir().unwrap();
        let zp = dir.path().join("locked.zip");
        {
            let mut z = zip::ZipWriter::new(File::create(&zp).unwrap());
            z.start_file("a.ini", zip::write::SimpleFileOptions::default().with_deprecated_encryption(b"pw")).unwrap();
            z.write_all(b"x").unwrap();
            z.finish().unwrap();
        }
        let e = extract(&zp, &dir.path().join("out")).unwrap_err().to_string();
        assert!(e.starts_with("This archive has a password") && !e.starts_with(DAMAGED), "{e}");

        let src = dir.path().join("src");
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join("a.ini"), b"x").unwrap();
        let p = dir.path().join("locked.7z");
        sevenz_rust2::compress_to_path_encrypted(&src, &p, "pw".into()).unwrap();
        let e = extract(&p, &dir.path().join("out7")).unwrap_err().to_string();
        assert!(e.starts_with("This archive has a password"), "{e}");
    }

    #[test]
    fn not_an_archive() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("x.bin");
        fs::write(&p, b"nope").unwrap();
        assert!(matches!(detect(&p), Err(Error::Archive(_))));
    }
}
