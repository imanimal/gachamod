//! Archive listing and extraction: .zip (zip), .7z (sevenz-rust2) and .rar (unrar, the bundled UnRAR source).
//! Every entry path is checked before anything is written: no absolute paths, drive letters, `..`, streams or device
//! names, so an archive cannot write outside its staging folder. Links and devices are skipped; only regular files
//! are extracted, never through a link, and never more files or bytes than the archive claims and the drive can hold.

use crate::error::{Error, Result};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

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
        _ => Err(Error::Archive("This isn't a .zip, .7z or .rar archive, so gachamod can't open it. Unpack it yourself, then drop the folder on gachamod".into())),
    }
}

/// A relative path that stays inside its base; None for anything unsafe.
pub fn safe_relative(name: &str) -> Option<PathBuf> {
    let name = name.replace('\\', "/");
    if name.starts_with('/') { return None; }
    // `:` is a drive letter or an alternate data stream (C:, file:stream); the rest can't be in a Windows name
    if name.chars().any(|c| c.is_control() || matches!(c, ':' | '<' | '>' | '"' | '|' | '?' | '*')) { return None; }
    let mut out = PathBuf::new();
    for part in name.split('/') {
        if part.is_empty() || part == "." { continue; }
        // Windows drops trailing dots and spaces, so ".. " or "..." would act like ".."
        let part = part.trim_end_matches(['.', ' ']);
        if part.is_empty() || reserved(part) { return None; }
        out.push(part);
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

/// A Windows shortcut-like file (.url, .lnk, .scf, .library-ms and kin). Explorer reads its icon path when it shows
/// the folder, and an icon on a network share sends the user's login hash there. Mods never need them.
pub fn shell_link(rel: &Path) -> bool {
    let ext = rel.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    matches!(ext.as_str(), "url" | "lnk" | "scf" | "library-ms" | "searchconnector-ms" | "website")
}

/// Where an archive entry goes, or None for one that is never extracted: an unsafe path or a shell link.
fn keep(name: &str) -> Option<PathBuf> { safe_relative(name).filter(|p| !shell_link(p)) }

/// A name Windows keeps for a device (`con`, `nul.txt`, `COM1.ini`): writing to it reaches the device, not a file.
fn reserved(part: &str) -> bool {
    let stem = part.split('.').next().unwrap_or("").trim_end_matches(' ').to_ascii_uppercase();
    if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") { return true; }
    let port = stem.strip_prefix("COM").or_else(|| stem.strip_prefix("LPT"));
    port.is_some_and(|n| matches!(n, "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"))
}

/// Most files and bytes one archive may unpack to. Mods stay far below this; an archive bomb doesn't.
pub const MAX_FILES: usize = 200_000;
pub const MAX_BYTES: u64 = 128 << 30;
/// A .rar's files are read into memory before they're written, so one file in a .rar can't be bigger than this.
const RAR_FILE_MAX: u64 = 512 << 20;

/// Past this many unpacked bytes, an archive may unpack to at most MAX_RATIO times its own size. Real mods
/// (textures, buffers) shrink a few times at most; a few MB that claim many GB is a bomb.
const RATIO_FREE: u64 = 1 << 30;
const MAX_RATIO: u64 = 200;

pub const TOO_BIG: &str = "This archive unpacks to more than 200,000 files or 128 GB, too much for one mod. Unpack it with 7-Zip, then drop one mod's folder on gachamod";
const TOO_DENSE: &str = "This archive says it unpacks to more than 200 times the file's size, which no mod does, so gachamod doesn't open it. Pick another file on the mod's page";
const RAR_TOO_BIG: &str = "This .rar holds a file over 512 MB, which gachamod can't unpack. Unpack it with 7-Zip, then drop the folder on gachamod";

/// What an archive says it holds, checked against the limits and the free space under `dest`. `written` is what
/// lands on disk. `decoded` also counts entries that are unpacked and thrown away (unsafe names, and what a solid
/// archive has to read through), which cost time but no space. `packed` is the archive's own size, None when it is
/// split across several files.
fn budget(files: usize, written: u64, decoded: u64, packed: Option<u64>, dest: &Path) -> Result<()> {
    let decoded = decoded.max(written);
    if files > MAX_FILES || decoded > MAX_BYTES { return Err(Error::Archive(TOO_BIG.into())); }
    if packed.is_some_and(|p| decoded > RATIO_FREE && decoded > p.saturating_mul(MAX_RATIO)) {
        return Err(Error::Archive(TOO_DENSE.into()));
    }
    crate::platform::ensure_room(dest, written)
}

/// Copy one entry, never more than the `claim` bytes the archive says it holds: more means a damaged or hostile file.
/// Writes go through a buffer of up to 1 MB (8 KB writes are slow on large files), flushed here so a full drive
/// still comes back as an error.
fn copy_entry(r: impl io::Read, out: File, claim: u64) -> io::Result<u64> {
    use io::Write;
    let size = usize::try_from(claim.saturating_add(1)).unwrap_or(usize::MAX).clamp(8 << 10, 1 << 20);
    let mut out = io::BufWriter::with_capacity(size, out);
    let n = io::copy(&mut r.take(claim.saturating_add(1)), &mut out)?;
    if n > claim { return Err(io::Error::new(io::ErrorKind::InvalidData, "a file is bigger than the archive says")); }
    out.flush()?;
    Ok(n)
}

/// Where `rel` goes under `dest`, with its folders made. None when something is in the way (a file where a folder
/// goes, a folder where the file goes) or a folder on the way is a link, so nothing is ever written through a link.
fn target(dest: &Path, rel: &Path, made: &mut HashSet<PathBuf>) -> Result<Option<PathBuf>> {
    let mut dir = dest.to_path_buf();
    for c in rel.parent().into_iter().flat_map(Path::components) {
        dir.push(c);
        if made.contains(&dir) { continue; }
        // Linux would keep `Textures` and `textures` apart, and the game under Wine would see two folders with one
        // name: a folder that is there in another case takes the files
        if cfg!(not(windows)) && fs::symlink_metadata(&dir).is_err() {
            if let Some(same) = same_name(&dir) { dir = same; if made.contains(&dir) { continue; } }
        }
        match fs::symlink_metadata(&dir) {
            Ok(m) if m.is_dir() && !m.file_type().is_symlink() => {}
            Ok(_) => return Ok(None),
            Err(e) if e.kind() == io::ErrorKind::NotFound => fs::create_dir(&dir)?,
            Err(e) => return Err(e.into()),
        }
        made.insert(dir.clone());
    }
    let t = match rel.file_name() { Some(name) => dir.join(name), None => dest.join(rel) };
    match fs::symlink_metadata(&t) {
        Ok(m) if !m.is_file() || m.file_type().is_symlink() => Ok(None),
        _ => Ok(Some(t)),
    }
}

/// A folder beside `path` with the same name in another case.
fn same_name(path: &Path) -> Option<PathBuf> {
    let name = path.file_name()?.to_string_lossy().to_lowercase();
    fs::read_dir(path.parent()?).ok()?.flatten().map(|e| e.path())
        .find(|p| p.is_dir() && p.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase() == name))
}

/// How a damaged archive's error starts, so a caller can tell it from others (and fetch the file again).
pub const DAMAGED: &str = "The archive is damaged or incomplete";

/// What a reader's error means for the player: the file is broken or cut short (a download that stopped early).
fn damaged(e: impl std::fmt::Display) -> Error { Error::detailed(Error::Archive(format!("{DAMAGED}. Download it again")), e) }

/// An archive with a password, or packed in a way these readers don't know. Downloading it again won't help, so
/// these don't start with DAMAGED.
const LOCKED: &str = "This archive has a password, which gachamod can't open. Unpack it with 7-Zip, then drop the folder on gachamod";
/// One volume of a .rar split over several downloads.
const VOLUME: &str = "This is one piece of a .rar that is split over several files. Download all of them, unpack them with 7-Zip, then drop the folder on gachamod";
const UNSUPPORTED: &str = "This archive is packed in a way gachamod can't open. Unpack it with 7-Zip, then drop the folder on gachamod";

/// The archive wants a password, or another one than it got.
pub fn is_locked(e: &Error) -> bool { matches!(e, Error::Archive(m) if m == LOCKED) }

fn zip_error(e: zip::result::ZipError) -> Error {
    use zip::result::ZipError as Z;
    match e {
        Z::InvalidPassword => Error::Archive(LOCKED.into()),
        // AES, as newer WinRAR locks a zip, is one this reader can't open even with the password
        Z::UnsupportedArchive(m) if m == Z::PASSWORD_REQUIRED || m.contains("AES") => Error::Archive(LOCKED.into()),
        Z::UnsupportedArchive(_) => Error::Archive(UNSUPPORTED.into()),
        Z::Io(e) if writing(&e) => e.into(),
        e => damaged(e),
    }
}

fn sevenz_error(e: sevenz_rust2::Error) -> Error {
    use sevenz_rust2::Error as S;
    match e {
        S::PasswordRequired | S::MaybeBadPassword(_) => Error::Archive(LOCKED.into()),
        S::UnsupportedCompressionMethod(_) | S::ExternalUnsupported | S::Unsupported(_) | S::UnsupportedVersion { .. } => Error::Archive(UNSUPPORTED.into()),
        S::Io(e, _) | S::FileOpen(e, _) if writing(&e) => e.into(),
        e => damaged(e),
    }
}

fn rar_error(e: unrar::error::UnrarError) -> Error {
    use unrar::error::Code as C;
    match e.code {
        C::MissingPassword | C::BadPassword => Error::Archive(LOCKED.into()),
        _ => damaged(e),
    }
}

/// An error from Windows about a file (a full drive, a protected folder, an antivirus), so the archive isn't what is broken.
fn writing(e: &io::Error) -> bool {
    use io::ErrorKind as K;
    matches!(e.kind(), K::StorageFull | K::QuotaExceeded | K::PermissionDenied | K::InvalidFilename) || matches!(e.raw_os_error(), Some(32 | 33 | crate::error::VIRUS | crate::error::VIRUS_DELETED))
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
                if f.is_file() { if let Some(p) = keep(name) { out.push(rel_string(&p)); } }
            }
        }
        Format::SevenZ => {
            let a = sevenz_rust2::Archive::open(path).map_err(sevenz_error)?;
            for e in &a.files {
                if !e.is_directory() { if let Some(p) = keep(e.name()) { out.push(rel_string(&p)); } }
            }
        }
        Format::Rar => {
            let arch = unrar::Archive::new(path).open_for_listing().map_err(rar_error)?;
            for e in arch {
                let e = e.map_err(rar_error)?;
                if e.is_file() { if let Some(p) = keep(&e.filename.to_string_lossy()) { out.push(rel_string(&p)); } }
            }
        }
    }
    Ok(out)
}

/// Extract every regular file into `dest` (created if needed). Returns the relative paths written.
pub fn extract(path: &Path, dest: &Path) -> Result<Vec<String>> { extract_with(path, dest, None, &mut |_| {}) }

/// `extract` with the archive's password, telling `written` the size of each file once it is out.
pub fn extract_with(path: &Path, dest: &Path, password: Option<&str>, written_bytes: &mut dyn FnMut(u64)) -> Result<Vec<String>> {
    let format = detect(path)?;
    fs::create_dir_all(dest)?;
    if fs::symlink_metadata(dest)?.file_type().is_symlink() {
        return Err(Error::Invalid(format!("{} is a link, so nothing was unpacked into it", dest.display())));
    }
    let packed = fs::metadata(path)?.len();
    let mut written = Vec::new();
    let mut made = HashSet::new();
    match format {
        Format::Zip => {
            let mut z = zip::ZipArchive::new(File::open(path)?).map_err(zip_error)?;
            let names = zip_names(&mut z)?;
            let (mut files, mut bytes) = (0usize, 0u64);
            for (i, name) in names.iter().enumerate() {
                let f = z.by_index_raw(i).map_err(zip_error)?;
                if f.is_file() && keep(name).is_some() { files += 1; bytes = bytes.saturating_add(f.size()); }
            }
            // zip entries are read one by one, so skipped ones are never unpacked
            budget(files, bytes, bytes, Some(packed), dest)?;
            let mut jobs: Vec<Entry> = Vec::with_capacity(files);
            let mut at: HashMap<String, usize> = HashMap::new();
            let key = |p: &Path| rel_string(p).to_lowercase();
            for (i, name) in names.iter().enumerate() {
                let (is_file, claim) = { let f = z.by_index_raw(i).map_err(zip_error)?; (f.is_file(), f.size()) };
                if !is_file { continue; }
                let Some(rel) = keep(name) else { continue };
                // under another entry's file there is nowhere to go
                if rel.ancestors().skip(1).any(|a| at.contains_key(&key(a))) { continue; }
                let Some(t) = target(dest, &rel, &mut made)? else { continue };
                // of two entries with one name the later one counts
                match at.entry(key(&rel)) {
                    std::collections::hash_map::Entry::Occupied(o) => { jobs[*o.get()].index = i; jobs[*o.get()].claim = claim; }
                    std::collections::hash_map::Entry::Vacant(v) => { v.insert(jobs.len()); jobs.push(Entry { index: i, to: t, claim }); }
                }
                written.push(rel_string(&rel));
            }
            unzip(path, &jobs, password, written_bytes)?;
        }
        Format::SevenZ => {
            let mut r = sevenz_rust2::ArchiveReader::open(path, password.map_or_else(sevenz_rust2::Password::empty, sevenz_rust2::Password::from)).map_err(sevenz_error)?;
            let wanted = |e: &sevenz_rust2::ArchiveEntry| !e.is_directory() && !e.is_anti_item() && keep(e.name()).is_some();
            let all = &r.archive().files;
            let (files, bytes) = all.iter().filter(|e| wanted(e)).fold((0usize, 0u64), |(n, b), e| (n + 1, b.saturating_add(e.size())));
            // every entry with a stream is decoded, kept or not (skipped ones are drained below)
            let decoded = all.iter().fold(0u64, |b, e| b.saturating_add(e.size()));
            budget(files, bytes, decoded, Some(packed), dest)?;
            let mut err: Option<Error> = None;
            let res = r.for_each_entries(|entry, reader| {
                // an entry without a stream is an empty file: it is written like any other (the reader is empty)
                let t = if wanted(entry) { keep(entry.name()).map(|rel| (target(dest, &rel, &mut made), rel)) } else { None };
                let (t, rel) = match t {
                    Some((Ok(Some(t)), rel)) => (t, rel),
                    Some((Err(e), _)) => { err = Some(e); return Err(io::Error::other("stopped").into()); }
                    _ => {
                        // solid archives must still be read through
                        io::copy(reader, &mut io::sink())?;
                        return Ok(true);
                    }
                };
                let copied = File::create(&t).and_then(|out| copy_entry(reader, out, entry.size()));
                match copied {
                    Ok(n) => { written_bytes(n); written.push(rel_string(&rel)); Ok(true) }
                    // a full drive is not a damaged archive; stop here, since a false return only ends this block
                    Err(e) if writing(&e) => { err = Some(e.into()); Err(io::Error::other("stopped").into()) }
                    Err(e) => Err(e.into()),
                }
            });
            if let Some(e) = err { return Err(e); }
            res.map_err(|e| if password.is_some() { Error::Archive(LOCKED.into()) } else { sevenz_error(e) })?;
        }
        Format::Rar => {
            let rar = || match password { Some(p) => unrar::Archive::with_password(path, p), None => unrar::Archive::new(path) };
            let entries = rar().open_for_listing().map_err(rar_error)?;
            // one piece of a split .rar: what fails in it is that the other pieces aren't there
            let split = entries.volume_info() != unrar::VolumeInfo::None;
            let rar_error = |e: unrar::error::UnrarError| { let e = rar_error(e); if split && !is_locked(&e) { Error::Archive(VOLUME.into()) } else { e } };
            let (mut files, mut bytes, mut decoded) = (0usize, 0u64, 0u64);
            for e in entries {
                let e = e.map_err(rar_error)?;
                if !e.is_file() { continue; }
                // a solid .rar unpacks skipped entries too, so every file counts toward what is decoded
                decoded = decoded.saturating_add(e.unpacked_size);
                if keep(&e.filename.to_string_lossy()).is_none() { continue; }
                if e.unpacked_size > RAR_FILE_MAX { return Err(Error::Archive(RAR_TOO_BIG.into())); }
                files += 1;
                bytes = bytes.saturating_add(e.unpacked_size);
            }
            // a .rar in several parts is bigger than this first file, so the size ratio can't be judged from it
            budget(files, bytes, decoded, (!split).then_some(packed), dest)?;
            let mut arch = rar().open_for_processing().map_err(rar_error)?;
            while let Some(header) = arch.read_header().map_err(rar_error)? {
                let entry = header.entry();
                let claim = entry.unpacked_size;
                let rel = entry.is_file().then(|| keep(&entry.filename.to_string_lossy())).flatten();
                let t = match rel { Some(rel) => target(dest, &rel, &mut made)?.map(|t| (t, rel)), None => None };
                if t.is_some() && claim > RAR_FILE_MAX { return Err(Error::Archive(RAR_TOO_BIG.into())); }
                // read the entry and write it ourselves, as for zip and 7z: UnRAR's own extraction would follow
                // symlink, hardlink and file-copy entries, which can point outside the folder
                arch = match t {
                    Some((t, rel)) => {
                        let (data, next) = header.read().map_err(rar_error)?;
                        if data.len() as u64 > claim { return Err(damaged("a file is bigger than the archive says")); }
                        fs::write(&t, &data)?;
                        written_bytes(data.len() as u64);
                        written.push(rel_string(&rel));
                        next
                    }
                    None => header.skip().map_err(rar_error)?,
                };
            }
        }
    }
    Ok(written)
}

/// A file of a zip and where it goes. `claim`: the size the zip says it has.
struct Entry { index: usize, to: PathBuf, claim: u64 }

/// Unpack a zip's files. Each is packed on its own, so several threads share the work, and a big skin takes a third of the
/// time.
fn unzip(path: &Path, jobs: &[Entry], password: Option<&str>, written_bytes: &mut dyn FnMut(u64)) -> Result<()> {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
    let bytes: u64 = jobs.iter().map(|j| j.claim).sum();
    let half = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 4);
    let threads = if jobs.len() < 4 || (bytes < 4 << 20 && jobs.len() < 100) { 1 } else { half };
    let (next, stop) = (AtomicUsize::new(0), AtomicBool::new(false));
    let work = |done: &std::sync::mpsc::Sender<u64>| -> Result<()> {
        let mut z = zip::ZipArchive::new(File::open(path)?).map_err(zip_error)?;
        while let Some(j) = jobs.get(next.fetch_add(1, Relaxed)).filter(|_| !stop.load(Relaxed)) {
            let mut f = match password { Some(p) => z.by_index_decrypt(j.index, p.as_bytes()), None => z.by_index(j.index) }.map_err(zip_error)?;
            let n = copy_entry(&mut f, File::create(&j.to)?, j.claim).map_err(|e| {
                if writing(&e) { return e.into(); }
                // a wrong password can slip through a zip's own check and only shows in the data
                if password.is_some() { return Error::Archive(LOCKED.into()); }
                if matches!(e.kind(), io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof) { damaged(e) } else { e.into() }
            })?;
            let _ = done.send(n);
        }
        Ok(())
    };
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::scope(|s| {
        let all: Vec<_> = (0..threads).map(|_| { let (tx, work, stop) = (tx.clone(), &work, &stop); s.spawn(move || work(&tx).inspect_err(|_| stop.store(true, Relaxed))) }).collect();
        drop(tx);
        for n in rx { written_bytes(n); }
        all.into_iter().try_for_each(|t| t.join().unwrap_or_else(|_| Err(Error::Archive(DAMAGED.into()))))
    })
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
    fn copy_entry_writes_all_and_refuses_more_than_claimed() {
        let d = tempfile::tempdir().unwrap();
        let big: Vec<u8> = (0..3_000_000u32).map(|i| i as u8).collect();
        let p = d.path().join("big.bin");
        assert_eq!(copy_entry(&big[..], File::create(&p).unwrap(), big.len() as u64).unwrap(), big.len() as u64);
        assert_eq!(fs::read(&p).unwrap(), big);
        let small = d.path().join("small.bin");
        assert_eq!(copy_entry(&b"abc"[..], File::create(&small).unwrap(), 3).unwrap(), 3);
        assert_eq!(fs::read(&small).unwrap(), b"abc");
        let err = copy_entry(&b"abcd"[..], File::create(d.path().join("over.bin")).unwrap(), 3).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    }

    /// Windows' codes for a file an antivirus stopped, wherever they come up: the archive isn't called damaged.
    #[test]
    #[cfg(windows)]
    fn an_antivirus_is_named_in_every_kind_of_archive() {
        for code in [225, 226] {
            let e = || io::Error::from_raw_os_error(code);
            assert!(writing(&e()));
            for said in [Error::from(e()), zip_error(zip::result::ZipError::Io(e())), sevenz_error(e().into()), sevenz_error(sevenz_rust2::Error::FileOpen(e(), "a.7z".into()))] {
                assert!(said.to_string().starts_with("An antivirus blocked a file. Allow it there"), "{said}");
            }
        }
    }

    #[test]
    fn unsafe_paths_are_refused() {
        assert_eq!(safe_relative("a/b.archive"), Some(PathBuf::from("a/b.archive")));
        assert_eq!(safe_relative("a\\b\\c.reds").map(|p| rel_string(&p)), Some("a/b/c.reds".into()));
        assert_eq!(safe_relative("./x"), Some(PathBuf::from("x")));
        for bad in ["../x", "a/../../x", "/etc/passwd", "C:/Windows/x", "C:\\x", "a/file:stream", ""] {
            assert!(safe_relative(bad).is_none(), "{bad}");
        }
        // Windows would read these as ".." or as a device
        for bad in [".. /x", "a/.../x", "a/. ./x", "\\\\server\\share\\x", "con", "a/NUL.txt", "lpt1.ini", "Com9", "COM¹.x", "conin$",
            "a/b?.ini", "a/b*.ini", "a<b", "a|b", "a\"b", "a\u{1}b", "a/b\0c"] {
            assert!(safe_relative(bad).is_none(), "{bad}");
        }
        // trailing dots and spaces are dropped, the way Windows would
        assert_eq!(safe_relative("Mod. /a.ini ").map(|p| rel_string(&p)), Some("Mod/a.ini".into()));
        assert_eq!(safe_relative("console.ini").map(|p| rel_string(&p)), Some("console.ini".into()));
        assert_eq!(safe_relative("COM10.ini").map(|p| rel_string(&p)), Some("COM10.ini".into()));
    }

    /// A zip whose entry names are these bytes with no Unicode flag, the way Windows' own zip writes them.
    fn zip_with_raw_names(path: &Path, names: &[Vec<u8>]) {
        let holders: Vec<String> = names.iter().enumerate().map(|(i, n)| ((b'a' + i as u8) as char).to_string().repeat(n.len())).collect();
        {
            let mut z = zip::ZipWriter::new(File::create(path).unwrap());
            for h in &holders {
                z.start_file(h.as_str(), zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)).unwrap();
                z.write_all(b"x").unwrap();
            }
            z.finish().unwrap();
        }
        let mut b = fs::read(path).unwrap();
        for (h, n) in holders.iter().zip(names) {
            let mut at = 0;
            while let Some(p) = b[at..].windows(h.len()).position(|w| w == h.as_bytes()) {
                b[at + p..at + p + h.len()].copy_from_slice(n);
                at += p + h.len();
            }
        }
        fs::write(path, b).unwrap();
    }

    #[test]
    fn names_from_chinese_and_japanese_pcs_read_right() {
        let dir = tempfile::tempdir().unwrap();
        let name = |e: &'static encoding_rs::Encoding, s: &str| { let mut v = e.encode(s).0.into_owned(); v.extend_from_slice(b"/a.ini"); v };
        let zp = dir.path().join("cn.zip");
        zip_with_raw_names(&zp, &[name(encoding_rs::GBK, "头发"), name(encoding_rs::GBK, "衣服")]);
        assert_eq!(list(&zp).unwrap(), ["头发/a.ini", "衣服/a.ini"]);
        let out = dir.path().join("cn");
        extract(&zp, &out).unwrap();
        assert!(out.join("头发/a.ini").is_file() && out.join("衣服/a.ini").is_file());
        let zp = dir.path().join("jp.zip");
        zip_with_raw_names(&zp, &[name(encoding_rs::SHIFT_JIS, "テスト")]);
        assert_eq!(list(&zp).unwrap(), ["テスト/a.ini"]);
        // plain names stay as they are
        let zp = dir.path().join("en.zip");
        zip_with_raw_names(&zp, &[b"Body/a.ini".to_vec()]);
        assert_eq!(list(&zp).unwrap(), ["Body/a.ini"]);
    }

    #[test]
    fn limits_hold() {
        let dir = tempfile::tempdir().unwrap();
        assert!(budget(10, 1 << 20, 1 << 20, Some(1 << 10), dir.path()).is_ok());
        assert_eq!(budget(MAX_FILES + 1, 0, 0, None, dir.path()).unwrap_err().to_string(), TOO_BIG);
        assert_eq!(budget(1, MAX_BYTES + 1, 0, None, dir.path()).unwrap_err().to_string(), TOO_BIG);
        // entries that are only drained still count toward the cap
        assert_eq!(budget(1, 10, MAX_BYTES + 1, None, dir.path()).unwrap_err().to_string(), TOO_BIG);
        // 2 GB from a 1 MB file is a bomb; from 100 MB, or split across parts, it isn't judged by ratio
        assert_eq!(budget(1, 0, 2 << 30, Some(1 << 20), dir.path()).unwrap_err().to_string(), TOO_DENSE);
        assert!(!budget(1, 0, 2 << 30, Some(100 << 20), dir.path()).is_err_and(|e| e.to_string() == TOO_DENSE));
        assert!(!budget(1, 0, 2 << 30, None, dir.path()).is_err_and(|e| e.to_string() == TOO_DENSE));
    }

    #[test]
    fn shell_links_are_left_out() {
        for p in ["a/readme.url", "Visit.LNK", "x.scf", "lib.library-ms", "s.searchconnector-ms", "a.website"] {
            assert!(shell_link(Path::new(p)), "{p}");
            assert!(keep(p).is_none(), "{p}");
        }
        assert!(!shell_link(Path::new("mod.ini")) && keep("Mod/mod.ini").is_some());
        let dir = tempfile::tempdir().unwrap();
        let zp = dir.path().join("m.zip");
        {
            let mut z = zip::ZipWriter::new(File::create(&zp).unwrap());
            let o = zip::write::SimpleFileOptions::default();
            for name in ["Mod/mod.ini", "Mod/GameBanana.url"] {
                z.start_file(name, o).unwrap();
                z.write_all(b"x").unwrap();
            }
            z.finish().unwrap();
        }
        assert_eq!(list(&zp).unwrap(), ["Mod/mod.ini"]);
        assert_eq!(extract(&zp, &dir.path().join("out")).unwrap(), ["Mod/mod.ini"]);
    }

    #[test]
    fn an_entry_bigger_than_it_claims_is_damage() {
        let dir = tempfile::tempdir().unwrap();
        let zp = dir.path().join("m.zip");
        {
            let mut z = zip::ZipWriter::new(File::create(&zp).unwrap());
            z.start_file("a.ini", zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)).unwrap();
            z.write_all(b"hello world").unwrap();
            z.finish().unwrap();
        }
        // say 3 bytes in both headers, with 11 stored
        let mut b = fs::read(&zp).unwrap();
        let at = |b: &[u8], sig: &[u8]| b.windows(4).position(|w| w == sig).unwrap();
        let (l, c) = (at(&b, b"PK\x03\x04"), at(&b, b"PK\x01\x02"));
        b[l + 22..l + 26].copy_from_slice(&3u32.to_le_bytes());
        b[c + 24..c + 28].copy_from_slice(&3u32.to_le_bytes());
        fs::write(&zp, &b).unwrap();
        let e = extract(&zp, &dir.path().join("out")).unwrap_err().to_string();
        assert!(e.starts_with(DAMAGED), "{e}");
        assert!(fs::metadata(dir.path().join("out/a.ini")).map_or(true, |m| m.len() <= 4));
    }

    #[test]
    fn nothing_is_written_through_what_is_in_the_way() {
        let dir = tempfile::tempdir().unwrap();
        let zp = dir.path().join("m.zip");
        {
            let mut z = zip::ZipWriter::new(File::create(&zp).unwrap());
            let o = zip::write::SimpleFileOptions::default();
            for name in ["x", "x/y.ini", "link/z.ini", "ok/a.ini"] {
                z.start_file(name, o).unwrap();
                z.write_all(b"data").unwrap();
            }
            z.finish().unwrap();
        }
        let out = dir.path().join("out");
        let outside = dir.path().join("outside");
        fs::create_dir_all(&out).unwrap();
        fs::create_dir_all(&outside).unwrap();
        // a junction left in the folder must not be followed
        #[cfg(windows)]
        let linked = std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(out.join("link")).arg(&outside)
            .output().is_ok_and(|o| o.status.success());
        #[cfg(not(windows))]
        let linked = std::os::unix::fs::symlink(&outside, out.join("link")).is_ok();
        let got = extract(&zp, &out).unwrap();
        assert!(got.contains(&"ok/a.ini".to_string()) && got.contains(&"x".to_string()));
        // "x" is a file, so "x/y.ini" has nowhere to go
        assert!(!got.contains(&"x/y.ini".to_string()));
        if linked {
            assert!(!got.contains(&"link/z.ini".to_string()));
            assert!(fs::read_dir(&outside).unwrap().next().is_none());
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
    fn many_files_unpack_side_by_side() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("skin.zip");
        let body = |i: usize| -> Vec<u8> { (0..120_000usize).map(|k| ((k * (i + 3)) >> 3) as u8).collect() };
        {
            let mut z = zip::ZipWriter::new(File::create(&p).unwrap());
            let o = zip::write::SimpleFileOptions::default();
            for i in 0..60 { z.start_file(format!("Skin/Textures/{i}.dds"), o).unwrap(); z.write_all(&body(i)).unwrap(); }
            // the same file in another case: Windows keeps one, the later
            z.start_file("Skin/mod.ini", o).unwrap(); z.write_all(b"old").unwrap();
            z.start_file("Skin/Mod.ini", o).unwrap(); z.write_all(b"new").unwrap();
            z.finish().unwrap();
        }
        let out = dir.path().join("out");
        let mut told = 0;
        extract_with(&p, &out, None, &mut |n| told += n).unwrap();
        for i in 0..60 { assert_eq!(fs::read(out.join(format!("Skin/Textures/{i}.dds"))).unwrap(), body(i), "{i}"); }
        if cfg!(windows) { assert_eq!(fs::read(out.join("Skin/mod.ini")).unwrap(), b"new"); }
        assert!(told >= 60 * 120_000);
        // cut short, it says so and doesn't hang
        let whole = fs::read(&p).unwrap();
        let mut broken = whole.clone();
        let mid = whole.len() / 3;
        broken[mid..mid + 4000].fill(0xff);
        fs::write(&p, broken).unwrap();
        let e = extract(&p, &dir.path().join("out2")).unwrap_err().to_string();
        assert!(e.starts_with(DAMAGED), "{e}");
    }

    /// The first and the second piece of a split .rar, each alone: a file starts in one and ends in the other.
    #[test]
    fn a_piece_of_a_split_rar_is_not_damage() {
        let dir = tempfile::tempdir().unwrap();
        for (name, hex) in [
            ("coat_part1.rar", "526172211a070100532a34450301000129c624d319021204040820502aefae00000c436f61742f436f61742e6962616263648f823d4203050001"),
            ("coat_part2.rar", "526172211a070100ed5534d70401000301aa85427e19020a04040820502aefae00000c436f61742f436f61742e69626566676819b23a3503050000"),
        ] {
            let p = dir.path().join(name);
            let bytes: Vec<u8> = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
            // the other piece isn't there
            fs::write(&p, bytes).unwrap();
            assert_eq!(extract(&p, &dir.path().join("out")).unwrap_err().to_string(), VOLUME, "{name}");
            fs::remove_file(&p).unwrap();
        }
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
        let e = extract(&zp, &dir.path().join("out")).unwrap_err();
        assert!(is_locked(&e) && !e.to_string().starts_with(DAMAGED), "{e}");
        assert!(is_locked(&extract_with(&zp, &dir.path().join("out"), Some("no"), &mut |_| {}).unwrap_err()));
        assert_eq!(extract_with(&zp, &dir.path().join("out"), Some("pw"), &mut |_| {}).unwrap(), ["a.ini"]);

        let src = dir.path().join("src");
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join("a.ini"), b"x").unwrap();
        let p = dir.path().join("locked.7z");
        sevenz_rust2::compress_to_path_encrypted(&src, &p, "pw".into()).unwrap();
        let e = extract(&p, &dir.path().join("out7")).unwrap_err();
        assert!(is_locked(&e), "{e}");
        assert!(is_locked(&extract_with(&p, &dir.path().join("out7"), Some("no"), &mut |_| {}).unwrap_err()));
        assert_eq!(extract_with(&p, &dir.path().join("out7"), Some("pw"), &mut |_| {}).unwrap(), ["a.ini"]);
    }

    #[test]
    fn not_an_archive() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("x.bin");
        fs::write(&p, b"nope").unwrap();
        assert!(matches!(detect(&p), Err(Error::Archive(_))));
    }
}
