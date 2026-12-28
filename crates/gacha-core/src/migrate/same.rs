//! Whether two folders hold the same mod, for an import that would bring in a copy of one that is here (someone who
//! switched managers has the older one's library full of them). Owner: MODTOOLS area.
//!
//! Compared are the mod's own files: what a manager adds (its files, pictures at the top, DISABLED in a name, a folder
//! around everything, Hestia's box) doesn't count, nor do keys changed in an ini. A recolour has the same file names and
//! sizes as the mod it's from, so files are read too: small ones whole, big ones in pieces all over, and all of it when
//! those are alike (a new tattoo is a few bytes of a big texture).

use crate::library;
use crate::managers::is_managers_file;
use std::collections::HashMap;
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// A mod's own files: name as every copy has it, where it is, size (0 for an ini, whose keys can be changed).
type Files = Vec<(String, PathBuf, u64)>;

fn part(name: &str) -> String {
    let l = name.to_lowercase();
    let shown = library::display_folder(&l);
    if library::is_off_ini(&l) { return shown.trim_end_matches(".disabled").to_string(); }
    shown.to_string()
}

fn files_of(dir: &Path) -> Files {
    let mut out: Files = Vec::new();
    let mut walk = walkdir::WalkDir::new(dir).follow_links(false).follow_root_links(true).min_depth(1).max_depth(16).into_iter();
    while let Some(Ok(e)) = walk.next() {
        let name = e.file_name().to_string_lossy();
        let is_dir = e.file_type().is_dir();
        if is_managers_file(&name, is_dir) { if is_dir { walk.skip_current_dir(); } continue; }
        if !e.file_type().is_file() { continue; }
        let Ok(rel) = e.path().strip_prefix(dir) else { continue };
        let parts: Vec<String> = rel.components().map(|c| part(&c.as_os_str().to_string_lossy())).filter(|p| p != "by_hestia").collect();
        let len = if library::is_ini(&name) || library::is_off_ini(&name) { 0 } else { e.metadata().map(|m| m.len()).unwrap_or(0) };
        out.push((parts.join("/"), e.path().to_path_buf(), len));
    }
    // an archive's own folder around everything, in one copy and not in the other
    while let Some(top) = out.first().and_then(|f| f.0.split_once('/')).map(|(t, _)| format!("{t}/")) {
        if !out.iter().all(|f| f.0.starts_with(&top)) { break; }
        for f in &mut out { f.0 = f.0[top.len()..].to_string(); }
    }
    // pictures at the top are the managers' or the page's
    out.retain(|f| f.0.contains('/') || !crate::previews::is_image_name(&f.0));
    out.sort();
    out
}

/// A mod's own files by name and size, for a quick look: two alike mods can still differ in what is in them.
pub(super) fn shape(dir: &Path) -> u64 { key(&files_of(dir)) }

fn key(files: &Files) -> u64 {
    let mut h = DefaultHasher::new();
    for (n, _, len) in files { n.hash(&mut h); len.hash(&mut h); }
    h.finish()
}

/// An ini's lines that say what the mod does: no comments, blank lines or keys. From No Reload's copy, where it has
/// changed the ini.
fn lines(p: &Path) -> Vec<String> {
    let kept = p.with_file_name(format!("{}_managed_backup", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
    let b = fs::read(if kept.is_file() { &kept } else { p }).unwrap_or_default();
    crate::ini::decode(&b).lines().map(|l| l.trim().to_lowercase()).filter(|l| !l.is_empty() && !l.starts_with(';'))
        .filter(|l| !matches!(l.split_once('=').map(|(k, _)| k.trim()), Some("key" | "back"))).collect()
}

const PIECE: usize = 16 * 1024;
const PIECES: u64 = 9;

fn alike(a: &Path, b: &Path, len: u64) -> bool {
    let read = |p: &Path, at: u64, n: usize| -> Option<Vec<u8>> {
        let mut f = fs::File::open(p).ok()?;
        f.seek(SeekFrom::Start(at)).ok()?;
        let mut v = Vec::with_capacity(n);
        f.take(n as u64).read_to_end(&mut v).ok()?;
        Some(v)
    };
    if len <= PIECE as u64 * PIECES { return matches!((read(a, 0, len as usize), read(b, 0, len as usize)), (Some(x), Some(y)) if x == y); }
    let step = (len - PIECE as u64) / (PIECES - 1);
    (0..PIECES).all(|i| matches!((read(a, i * step, PIECE), read(b, i * step, PIECE)), (Some(x), Some(y)) if x == y))
}

/// Every byte of two big files whose pieces are alike.
fn equal(a: &Path, b: &Path, len: u64) -> bool {
    if len <= PIECE as u64 * PIECES { return true; }
    let (Ok(a), Ok(b)) = (fs::File::open(a), fs::File::open(b)) else { return false };
    let (mut a, mut b) = (BufReader::with_capacity(1 << 20, a), BufReader::with_capacity(1 << 20, b));
    loop {
        let n = match (a.fill_buf(), b.fill_buf()) {
            (Ok(x), Ok(y)) if x.is_empty() || y.is_empty() => return x.is_empty() && y.is_empty(),
            (Ok(x), Ok(y)) => { let n = x.len().min(y.len()); if x[..n] != y[..n] { return false; } n }
            _ => return false,
        };
        a.consume(n);
        b.consume(n);
    }
}

/// The mods that are here, to find the same one among by its files.
pub(super) struct Here { by_key: HashMap<u64, Vec<(PathBuf, Files)>> }

impl Here {
    pub fn new(dirs: &[PathBuf]) -> Here {
        let mut h = Here { by_key: HashMap::new() };
        h.add(dirs);
        h
    }

    pub fn add(&mut self, dirs: &[PathBuf]) { for (d, f) in crate::ini::spread(dirs, |d| (d.clone(), files_of(d))) { self.put(d, f); } }

    fn put(&mut self, dir: PathBuf, files: Files) { if !files.is_empty() { self.by_key.entry(key(&files)).or_default().push((dir, files)); } }

    /// The folder with the same mod as `dir`, if there is one.
    pub fn twin(&self, dir: &Path) -> Option<&Path> {
        let files = files_of(dir);
        let ini = |n: &str| library::is_ini(&n[n.rfind('/').map_or(0, |i| i + 1)..]);
        let all = |other: &Files, same: &dyn Fn(&Path, &Path, u64) -> bool| files.iter().zip(other).all(|((n, a, len), (m, b, _))| n == m && if *len == 0 && ini(n) { lines(a) == lines(b) } else { same(a, b, *len) });
        self.by_key.get(&key(&files))?.iter().filter(|(d, _)| d != dir).find(|(_, other)| all(other, &alike) && all(other, &equal)).map(|(d, _)| d.as_path())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(dir: &Path, files: &[(&str, &[u8])]) { for (n, b) in files { let p = dir.join(n); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, b).unwrap(); } }

    /// A copy is the same mod whatever a manager did around it; a recolour, an update and another mod aren't.
    #[test]
    fn the_same_mod_in_another_manager() {
        let t = tempfile::tempdir().unwrap();
        let big = |seed: u8| (0..400_000usize).map(|i| (i % 251) as u8 ^ if i > 200_000 && i < 230_000 { seed } else { 0 }).collect::<Vec<u8>>();
        let ini = b"; Ellen\r\n[KeySwap]\r\nkey = VK_UP\r\n[TextureOverrideBody]\r\nhash = 11112222\r\n";
        let at = |n: &str| t.path().join(n);
        write(&at("mods/Ellen/DISABLED_Maid"), &[("mod.ini", ini), ("Body.dds", &big(0)), ("Night/n.ini", b"[A]"), (".gachamod.json", b"{}"), ("preview.png", b"p")]);
        let here = Here::new(&[at("mods/Ellen/DISABLED_Maid")]);
        // another key, a folder around it, its own files and picture, a variant off, off by its inis
        write(&at("lib/a"), &[("Ellen Maid v1/mod.ini", b"[KeySwap]\nkey = VK_F6\n[TextureOverrideBody]\nhash = 11112222\n"), ("Ellen Maid v1/Body.dds", &big(0)), ("Ellen Maid v1/DISABLED_Night/n.ini", b"[A]"), ("mod.json", b"{}"), ("Ellen Maid v1/cover.jpg", b"q")]);
        write(&at("lib/b"), &[("DISABLED_mod.ini", ini), ("Body.dds", &big(0)), ("Night/n.ini.disabled", b"[A]")]);
        assert_eq!(here.twin(&at("lib/a")), Some(at("mods/Ellen/DISABLED_Maid").as_path()));
        assert_eq!(here.twin(&at("lib/b")), Some(at("mods/Ellen/DISABLED_Maid").as_path()));
        // the same names and sizes, other colours in one place
        write(&at("lib/recolour"), &[("mod.ini", ini), ("Body.dds", &big(9)), ("Night/n.ini", b"[A]")]);
        // or a small one where no piece is read
        let mut tattoo = big(0);
        for b in &mut tattoo[20_000..20_010] { *b ^= 1; }
        write(&at("lib/tattoo"), &[("mod.ini", ini), ("Body.dds", &tattoo), ("Night/n.ini", b"[A]")]);
        write(&at("lib/update"), &[("mod.ini", b"[TextureOverrideBody]\nhash = 11112223\n"), ("Body.dds", &big(0)), ("Night/n.ini", b"[A]")]);
        write(&at("lib/more"), &[("mod.ini", ini), ("Body.dds", &big(0)), ("Night/n.ini", b"[A]"), ("Hat.buf", b"1")]);
        for n in ["recolour", "tattoo", "update", "more"] { assert_eq!(here.twin(&at("lib").join(n)), None, "{n}"); }
        // nothing in it is no mod
        write(&at("lib/empty"), &[("mod.json", b"{}")]);
        assert_eq!(here.twin(&at("lib/empty")), None);
    }
}
