//! Which picture shows a mod, and fetching one from the web. Owner: BACKEND area (docs/spec.md, "Previews").
//!
//! Mods ship their textures as images too (a `Body_Diffuse.jpg` next to the ini), so "the first image in the folder"
//! is often a texture. A picture counts as a preview only when it is named `preview.*`, or when it is a root-level
//! image that no ini of the mod loads and whose name or folder doesn't look like a texture.

use crate::error::{Error, Result};
use crate::library::{Kind, Listing};
use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::SystemTime;

pub const IMAGE_EXT: &[&str] = &["png", "jpg", "jpeg", "webp", "gif"];
/// Pictures bigger than this are refused.
pub const MAX_BYTES: usize = 25 * 1024 * 1024;

fn ext_of(name: &str) -> String {
    name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default()
}

fn stem_of(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    base.rsplit_once('.').map(|(s, _)| s).unwrap_or(base).to_ascii_lowercase()
}

/// An image type the app shows (png, jpg, jpeg, webp, gif).
pub fn is_image_name(name: &str) -> bool { IMAGE_EXT.contains(&ext_of(name).as_str()) }

/// `preview.png`, `Preview.JPG` ...
pub fn is_preview_name(name: &str) -> bool { is_image_name(name) && stem_of(name) == "preview" }

/// True when a path inside a mod (forward or back slashes) looks like a texture: a .dds, a file in a folder named
/// like "Textures" or "tex", or a name like `Body_Diffuse`, `Hair_LightMap`, `NormalMap`, `MaterialMap`,
/// `Texture01`, `Face_d.jpg` or `Face_n.png`.
pub fn looks_like_texture(rel: &str) -> bool {
    let l = rel.to_ascii_lowercase().replace('\\', "/");
    if ext_of(&l) == "dds" { return true; }
    let mut parts: Vec<&str> = l.split('/').filter(|p| !p.is_empty()).collect();
    parts.pop();
    if parts.iter().any(|p| p.contains("texture") || matches!(*p, "tex" | "texs" | "textures")) { return true; }
    let stem = stem_of(&l);
    ["diffuse", "lightmap", "normalmap", "materialmap", "texture"].iter().any(|w| stem.contains(w))
        || stem.ends_with("_d") || stem.ends_with("_n")
}

/// Lower-case path inside `root` with forward slashes, or None when `p` leaves it.
fn rel_inside(root: &Path, p: &Path) -> Option<String> {
    let rel = p.strip_prefix(root).ok()?;
    let mut out: Vec<String> = Vec::new();
    for c in rel.components() {
        match c {
            Component::Normal(s) => out.push(s.to_string_lossy().to_lowercase()),
            Component::ParentDir => { out.pop()?; }
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!out.is_empty()).then(|| out.join("/"))
}

/// Every file the mod's ini files load (`filename = Textures\Body.jpg`), as lower-case paths inside `dir` with
/// forward slashes.
pub fn ini_referenced(dir: &Path) -> HashSet<String> {
    let mut out = HashSet::new();
    for e in walkdir::WalkDir::new(dir).max_depth(8).into_iter().flatten() {
        if !e.file_type().is_file() { continue; }
        let name = e.file_name().to_string_lossy().to_ascii_lowercase();
        if !name.ends_with(".ini") || name == "desktop.ini" { continue; }
        // an ini this big is generated data, not a list of textures
        if e.metadata().is_ok_and(|m| m.len() > 8 * 1024 * 1024) { continue; }
        let Ok(bytes) = std::fs::read(e.path()) else { continue };
        let base = e.path().parent().unwrap_or(dir);
        out.extend(filenames(&String::from_utf8_lossy(&bytes)).filter_map(|v| loaded_path(dir, base, v)));
    }
    out
}

/// The files an ini's `filename` lines name, as written.
fn filenames(text: &str) -> impl Iterator<Item = &str> {
    text.lines().map(str::trim).filter(|l| !l.starts_with(';')).filter_map(|l| l.split_once('='))
        .filter(|(k, _)| k.trim().eq_ignore_ascii_case("filename"))
        .map(|(_, v)| v.split(';').next().unwrap_or("").trim().trim_matches('"').trim())
        .filter(|v| !v.is_empty())
}

/// The file `v` names in an ini in `base`, as a lower-case path inside `dir`.
fn loaded_path(dir: &Path, base: &Path, v: &str) -> Option<String> {
    let joined: PathBuf = v.split(['/', '\\']).fold(base.to_path_buf(), |p, part| if part.is_empty() { p } else { p.join(part) });
    rel_inside(dir, &joined)
}

type NamedCache = HashMap<PathBuf, (SystemTime, u64, Arc<Vec<String>>)>;
/// The pictures each ini names, by the ini's size and time, so a scan doesn't read every ini again for them.
static NAMED: LazyLock<Mutex<NamedCache>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// `ini_referenced` of a folder that was read already, for pictures only.
fn pictures_referenced(dir: &Path, here: &Listing) -> HashSet<String> {
    let mut out = HashSet::new();
    here.files(8, &|_| true, &mut |_, _, s| {
        let name = s.name.to_ascii_lowercase();
        if !name.ends_with(".ini") || name == "desktop.ini" || s.len > 8 * 1024 * 1024 { return; }
        let known = NAMED.lock().ok().and_then(|c| c.get(&s.path).filter(|(t, n, _)| *t == s.time && *n == s.len).map(|(_, _, v)| v.clone()));
        let named = known.or_else(|| {
            let bytes = std::fs::read(&s.path).ok()?;
            let v: Arc<Vec<String>> = Arc::new(filenames(&String::from_utf8_lossy(&bytes)).filter(|v| {
                let v = v.to_ascii_lowercase();
                IMAGE_EXT.iter().any(|x| v.contains(&format!(".{x}")))
            }).map(str::to_string).collect());
            if let Ok(mut c) = NAMED.lock() {
                if c.len() > 50_000 { c.clear(); }
                c.insert(s.path.clone(), (s.time, s.len, v.clone()));
            }
            Some(v)
        });
        let base = s.path.parent().unwrap_or(dir);
        for v in named.iter().flat_map(|v| v.iter()) { out.extend(loaded_path(dir, base, v)); }
    });
    out
}

/// The first root-level image of a mod (by name) that is a picture and not a texture, from the file names in its
/// root. `skip` leaves out names the caller doesn't want (the installer's own downloaded preview).
pub fn root_picture(dir: &Path, files: &[String], skip: impl Fn(&str) -> bool) -> Option<String> {
    first_not_loaded(files, skip, || ini_referenced(dir))
}

/// `root_picture` of a mod's folder that was read already.
pub(crate) fn root_picture_in(dir: &Path, here: &Listing, files: &[String]) -> Option<String> {
    first_not_loaded(files, |_| false, || pictures_referenced(dir, here))
}

fn first_not_loaded(files: &[String], skip: impl Fn(&str) -> bool, loaded: impl FnOnce() -> HashSet<String>) -> Option<String> {
    let mut images: Vec<&String> = files.iter().filter(|f| is_image_name(f) && !skip(f) && !looks_like_texture(f)).collect();
    if images.is_empty() { return None; }
    images.sort_by_key(|f| f.to_ascii_lowercase());
    let loaded = loaded();
    images.into_iter().find(|f| !loaded.contains(&f.to_lowercase())).cloned()
}

/// The image type for a Content-Type header, or None when it isn't a picture the app shows.
pub fn ext_for_type(content_type: &str) -> Option<&'static str> {
    let t = content_type.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    match t.as_str() {
        "image/png" => Some("png"),
        "image/jpeg" | "image/jpg" | "image/pjpeg" => Some("jpg"),
        "image/webp" => Some("webp"),
        "image/gif" => Some("gif"),
        _ => None,
    }
}

/// A picture deeper in the mod when its root has none ("Velina/Preview/cover.jpg"): up to three folders down,
/// preview-named files first, then the shallowest, then by name. Textures, files an ini loads and anything in a
/// disabled folder are left out. Returns the path inside `dir` with forward slashes.
pub(crate) fn nested_picture(dir: &Path, here: &Listing) -> Option<String> {
    let mut found: Vec<(bool, usize, String)> = Vec::new();
    // root files are root_picture's
    here.files(4, &|s| !s.name.to_ascii_lowercase().starts_with("disabled"), &mut |rel, depth, s| {
        if depth < 2 || found.len() > 200 || !is_image_name(&s.name) || looks_like_texture(&rel) { return; }
        found.push((!is_preview_name(&s.name) && !crate::managers::is_cover_name(&s.name), depth, rel));
    });
    if found.is_empty() { return None; }
    found.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then_with(|| a.2.to_ascii_lowercase().cmp(&b.2.to_ascii_lowercase())));
    let loaded = pictures_referenced(dir, here);
    found.into_iter().map(|(_, _, rel)| rel).find(|rel| !loaded.contains(&rel.to_lowercase()))
}

/// Download a picture from an https link. Returns its bytes and extension (png, jpg, webp or gif).
pub async fn download(http: &reqwest::Client, link: &str) -> Result<(Vec<u8>, String)> {
    let u = url::Url::parse(link.trim()).map_err(|_| Error::Invalid("That isn't a web link".into()))?;
    if u.scheme() != "https" { return Err(Error::Invalid("Only https links can be used for a preview".into())); }
    let site = crate::download::site_of(u.as_str());
    let mut resp = http.get(u).timeout(std::time::Duration::from_secs(30)).send().await.map_err(|e| Error::unreachable(&site, e.without_url()))?;
    if !resp.status().is_success() {
        return Err(Error::Site { site, status: resp.status().as_u16(), message: "The picture didn't load".into() });
    }
    let ctype = resp.headers().get(reqwest::header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    let ext = ext_for_type(&ctype).ok_or_else(|| Error::Invalid("That link isn't a PNG, JPG, WebP, or GIF picture".into()))?;
    if resp.content_length().is_some_and(|n| n as usize > MAX_BYTES) { return Err(Error::Invalid("That picture is over 25 MB".into())); }
    let mut bytes = Vec::new();
    while let Some(chunk) = resp.chunk().await.map_err(|e| Error::unreachable(&site, e.without_url()))? {
        bytes.extend_from_slice(&chunk);
        if bytes.len() > MAX_BYTES { return Err(Error::Invalid("That picture is over 25 MB".into())); }
    }
    if bytes.is_empty() { return Err(Error::Invalid("That picture is empty".into())); }
    Ok((bytes, ext.to_string()))
}

// ── thumbnails ──
//
// Mod cards show a small copy of the preview, so a grid of 4K screenshots doesn't decode 4K pictures. The copies live
// in `<data>/cache/thumbs` (library::thumbs_dir); the drawer and the lightbox keep using the full picture.

/// The shorter side of a thumbnail, in pixels: sharp on a mod card at 150% display scaling.
pub const THUMB_SIDE: u32 = 400;
/// The most pixels a picture may have to get a thumbnail made here.
const MAX_THUMB_PIXELS: u64 = 40_000_000;

/// What the cache has for a picture.
#[derive(Debug, Clone, PartialEq)]
pub enum Thumb {
    Ready(PathBuf),
    /// Nothing to make: a remote picture, a GIF (a copy would stop moving), one already about thumbnail size, or one
    /// that can't be read.
    NotNeeded,
    ToMake,
}

/// A local picture's thumbnail name (no extension), from its file name, size and modified time: a mod folder that is
/// renamed or turned off keeps its thumbnail, and a changed picture gets a new one. `seen`: the size and time when the
/// caller has them already.
fn thumb_key(preview: &str, seen: Option<(u64, SystemTime)>) -> Option<String> {
    use sha2::{Digest, Sha256};
    if preview.contains("://") { return None; }
    let p = Path::new(preview);
    let name = p.file_name()?.to_string_lossy().to_lowercase();
    if !is_image_name(&name) || ext_of(&name) == "gif" { return None; }
    let (len, time) = match seen {
        Some(s) => s,
        None => std::fs::metadata(p).ok().filter(|m| m.is_file()).map(|m| (m.len(), m.modified().unwrap_or(SystemTime::UNIX_EPOCH)))?,
    };
    let t = time.duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let mut h = Sha256::new();
    h.update(name.as_bytes());
    h.update(len.to_le_bytes());
    h.update(t.to_le_bytes());
    Some(hex::encode(&h.finalize()[..10]))
}

/// The thumbnails in `cache` with the time each was last written, read once for a whole scan.
pub(crate) fn kept_thumbs(cache: &Path) -> HashMap<String, SystemTime> {
    Listing::top(cache).unwrap_or_default().all.into_iter().filter(|s| s.kind == Kind::File).map(|s| (s.name, s.time)).collect()
}

/// `find_thumb` from the size and time a folder lists for the picture and from `kept_thumbs`, with no file opened.
/// None when that doesn't settle it (not made yet, or its time is due for `in_use`): `find_thumb` knows.
pub(crate) fn find_kept(cache: &Path, kept: &HashMap<String, SystemTime>, preview: &str, seen: (u64, SystemTime)) -> Option<Thumb> {
    let key = thumb_key(preview, Some(seen))?;
    let there = |ext: &str| {
        let name = format!("{key}.{ext}");
        kept.get(&name).is_some_and(|t| !stale(*t)).then(|| cache.join(name))
    };
    there("jpg").or_else(|| there("png")).map(Thumb::Ready).or_else(|| there("none").map(|_| Thumb::NotNeeded))
}

fn stale(written: SystemTime) -> bool {
    written < SystemTime::now() - std::time::Duration::from_secs(crate::storage::THUMB_DAYS * 86_400 / 2)
}

/// Look up a picture's thumbnail in `cache` without making it.
pub fn find_thumb(cache: &Path, preview: &str) -> Thumb {
    let Some(key) = thumb_key(preview, None) else { return Thumb::NotNeeded };
    for ext in ["jpg", "png"] {
        let p = cache.join(format!("{key}.{ext}"));
        if in_use(&p) { return Thumb::Ready(p); }
    }
    if in_use(&cache.join(format!("{key}.none"))) { Thumb::NotNeeded } else { Thumb::ToMake }
}

/// True when the cache file is there. One last written over half the cache's age limit ago gets today's time, so the
/// startup prune (storage::prune_caches) takes only thumbnails nothing shows anymore. At most one write a month each.
fn in_use(p: &Path) -> bool {
    let Ok(m) = std::fs::metadata(p) else { return false };
    if !m.is_file() { return false; }
    if m.modified().is_ok_and(stale) {
        let _ = std::fs::File::options().write(true).open(p).and_then(|f| f.set_modified(SystemTime::now()));
    }
    true
}

/// The picture's thumbnail, made now when it isn't in `cache` yet (one picture: fine on a user's click, too slow for a
/// whole scan, which uses `make_thumbs_later`). None when the full picture should show.
pub fn thumb_now(cache: &Path, preview: &str) -> Option<PathBuf> {
    match find_thumb(cache, preview) {
        Thumb::Ready(p) => Some(p),
        Thumb::NotNeeded => None,
        Thumb::ToMake => make_thumb(cache, preview),
    }
}

/// Make a thumbnail: JPEG, or PNG when the picture has see-through parts. A picture that is already small or can't
/// be read gets a `.none` marker so it isn't tried again.
fn make_thumb(cache: &Path, preview: &str) -> Option<PathBuf> {
    use image::ImageReader;
    let key = thumb_key(preview, None)?;
    std::fs::create_dir_all(cache).ok()?;
    let made = (|| {
        let (w, h) = ImageReader::open(preview).ok()?.with_guessed_format().ok()?.into_dimensions().ok()?;
        if w.min(h) <= THUMB_SIDE * 5 / 4 { return None; }
        // past 40 MP (about 8K by 5K, 160 MB decoded) a picture is left to the webview, so a tiny file that claims a
        // huge size can't hold hundreds of MB here on each of the thumbnail threads
        if u64::from(w) * u64::from(h) > MAX_THUMB_PIXELS { return None; }
        // read whole first: Windows won't rename a mod's folder (turning it off, removing it) while a file in it is
        // open, and decoding a big picture takes up to seconds
        let bytes = std::fs::read(preview).ok()?;
        let img = ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?.decode().ok()?;
        let k = THUMB_SIDE as f64 / w.min(h) as f64;
        // averages each block of pixels: several times faster than a filter on a 4K picture, and as sharp this small
        let small = img.thumbnail_exact(((w as f64 * k).round() as u32).max(1), ((h as f64 * k).round() as u32).max(1));
        let clear = small.color().has_alpha() && small.to_rgba8().pixels().any(|p| p[3] < 255);
        let ext = if clear { "png" } else { "jpg" };
        let out = cache.join(format!("{key}.{ext}"));
        // written next to it first, so the webview never reads half a file
        let tmp = cache.join(format!("{key}.{ext}.part"));
        let wrote = if clear {
            small.save_with_format(&tmp, image::ImageFormat::Png).is_ok()
        } else {
            std::fs::File::create(&tmp).ok().is_some_and(|f| {
                let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(std::io::BufWriter::new(f), 82);
                enc.encode_image(&small.to_rgb8()).is_ok()
            })
        };
        if !wrote || std::fs::rename(&tmp, &out).is_err() { let _ = std::fs::remove_file(&tmp); return None; }
        Some(out)
    })();
    // one that can't be read now (online only, held by another program) is tried again another time
    if made.is_none() && std::fs::File::open(preview).and_then(|mut f| std::io::Read::read(&mut f, &mut [0])).is_ok() { let _ = std::fs::write(cache.join(format!("{key}.none")), b""); }
    made
}

/// Pictures waiting for a thumbnail in the order the scan found them, the threads working through them, and the
/// thumbnails made since the hook last heard.
struct Work {
    queue: std::collections::VecDeque<(PathBuf, String)>,
    queued: HashSet<String>,
    threads: usize,
    made: Vec<(String, String)>,
    told: Option<std::time::Instant>,
}

static WORK: std::sync::LazyLock<std::sync::Mutex<Work>> = std::sync::LazyLock::new(|| std::sync::Mutex::new(Work {
    queue: Default::default(), queued: HashSet::new(), threads: 0, made: Vec::new(), told: None,
}));

type ThumbsHook = Box<dyn Fn(Vec<(String, String)>) + Send + Sync>;
static ON_THUMBS: std::sync::OnceLock<ThumbsHook> = std::sync::OnceLock::new();

/// Hear about thumbnails `make_thumbs_later` made, as (preview, thumbnail) path pairs, a few at a time, so cards
/// shown before they existed can switch to them without another scan.
pub fn on_thumbs(f: impl Fn(Vec<(String, String)>) + Send + Sync + 'static) { let _ = ON_THUMBS.set(Box::new(f)); }

fn tell(made: Vec<(String, String)>) {
    if made.is_empty() { return; }
    if let Some(f) = ON_THUMBS.get() { f(made); }
}

/// Threads making thumbnails at once: half the cores, at most 4.
fn threads_wanted() -> usize { std::thread::available_parallelism().map(|n| (n.get() / 2).clamp(1, 4)).unwrap_or(2) }

/// Below normal priority, so a game running next to the app doesn't feel the thumbnails being made.
#[cfg(windows)]
pub(crate) fn lower_priority() {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};
    // SAFETY: the pseudo handle of the calling thread is always valid
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL); }
}
#[cfg(not(windows))]
pub(crate) fn lower_priority() {}

/// Make these pictures' thumbnails on background threads, several at once. Each one made is passed to the
/// `on_thumbs` hook, and the next scan picks them up too.
pub fn make_thumbs_later(cache: &Path, previews: Vec<String>) {
    if previews.is_empty() { return; }
    let Ok(mut w) = WORK.lock() else { return };
    for p in previews {
        if w.queued.insert(p.clone()) { w.queue.push_back((cache.to_path_buf(), p)); }
    }
    let spawn = threads_wanted().min(w.queue.len()).saturating_sub(w.threads);
    w.threads += spawn;
    drop(w);
    for _ in 0..spawn {
        if std::thread::Builder::new().name("thumbs".into()).spawn(thumb_worker).is_err() {
            if let Ok(mut w) = WORK.lock() { w.threads -= 1; }
        }
    }
}

fn thumb_worker() {
    lower_priority();
    loop {
        let next = {
            let Ok(mut w) = WORK.lock() else { return };
            match w.queue.pop_front() {
                Some(x) => { w.queued.remove(&x.1); x }
                None => {
                    // the last ones made go out as this thread ends, so none wait for a batch that never fills
                    w.threads -= 1;
                    let rest = std::mem::take(&mut w.made);
                    drop(w);
                    tell(rest);
                    return;
                }
            }
        };
        let thumb = match find_thumb(&next.0, &next.1) {
            Thumb::ToMake => make_thumb(&next.0, &next.1),
            Thumb::Ready(p) => Some(p),
            Thumb::NotNeeded => None,
        };
        let Some(thumb) = thumb else { continue };
        let batch = {
            let Ok(mut w) = WORK.lock() else { return };
            w.made.push((next.1, thumb.to_string_lossy().into_owned()));
            // a few at a time: each batch makes every card check for its thumbnail
            if w.told.map_or(true, |t| t.elapsed() >= std::time::Duration::from_millis(250)) {
                w.told = Some(std::time::Instant::now());
                std::mem::take(&mut w.made)
            } else { Vec::new() }
        };
        tell(batch);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumbnails_shrink_big_pictures_only() {
        let dir = std::env::temp_dir().join(format!("gachamod-test-thumbs-{}-{}", std::process::id(), crate::library::new_id()));
        let cache = dir.join("cache");
        std::fs::create_dir_all(&dir).unwrap();
        let big = dir.join("preview.png");
        image::RgbImage::from_pixel(1200, 800, image::Rgb([200, 40, 40])).save(&big).unwrap();
        let small = dir.join("small.png");
        image::RgbImage::from_pixel(300, 200, image::Rgb([0, 0, 0])).save(&small).unwrap();
        let (big, small) = (big.to_string_lossy().into_owned(), small.to_string_lossy().into_owned());

        assert_eq!(find_thumb(&cache, &big), Thumb::ToMake);
        let t = thumb_now(&cache, &big).unwrap();
        assert!(t.to_string_lossy().ends_with(".jpg"));
        assert_eq!(image::image_dimensions(&t).unwrap(), (600, 400));
        assert_eq!(find_thumb(&cache, &big), Thumb::Ready(t));

        assert_eq!(thumb_now(&cache, &small), None);
        assert_eq!(find_thumb(&cache, &small), Thumb::NotNeeded);
        assert_eq!(find_thumb(&cache, "https://example.com/a.png"), Thumb::NotNeeded);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_thumbnail_in_use_survives_the_startup_prune() {
        let dir = std::env::temp_dir().join(format!("gachamod-test-prune-{}-{}", std::process::id(), crate::library::new_id()));
        let cache = dir.join("cache").join("thumbs");
        std::fs::create_dir_all(&dir).unwrap();
        let pic = dir.join("preview.png");
        image::RgbImage::from_pixel(1200, 800, image::Rgb([20, 40, 200])).save(&pic).unwrap();
        let pic = pic.to_string_lossy().into_owned();
        let thumb = thumb_now(&cache, &pic).unwrap();
        let orphan = cache.join("gone.jpg");
        std::fs::write(&orphan, b"x").unwrap();
        let age = |p: &Path| {
            let old = std::time::SystemTime::now() - std::time::Duration::from_secs(90 * 86_400);
            std::fs::File::options().write(true).open(p).unwrap().set_modified(old).unwrap();
        };
        age(&thumb);
        age(&orphan);

        assert_eq!(find_thumb(&cache, &pic), Thumb::Ready(thumb.clone()));
        crate::storage::prune_caches(&dir);
        assert!(thumb.is_file(), "a thumbnail a card still shows stays");
        assert!(!orphan.exists(), "one nothing uses goes");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn thumbnails_made_later_reach_the_hook() {
        let dir = std::env::temp_dir().join(format!("gachamod-test-later-{}-{}", std::process::id(), crate::library::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let pics: Vec<String> = (0..3u8).map(|i| {
            let p = dir.join(format!("shot{i}.png"));
            image::RgbImage::from_pixel(1000, 700, image::Rgb([i * 50, 0, 0])).save(&p).unwrap();
            p.to_string_lossy().into_owned()
        }).collect();
        let (tx, rx) = std::sync::mpsc::channel::<(String, String)>();
        let tx = std::sync::Mutex::new(tx);
        on_thumbs(move |made| { if let Ok(tx) = tx.lock() { for m in made { let _ = tx.send(m); } } });
        make_thumbs_later(&dir.join("cache"), pics.clone());
        let mut got = HashSet::new();
        while got.len() < pics.len() {
            // the queue is every test's that scans, and its threads run below normal priority
            let (preview, thumb) = rx.recv_timeout(std::time::Duration::from_secs(120)).expect("every thumbnail is told");
            if pics.contains(&preview) { assert!(Path::new(&thumb).is_file()); got.insert(preview); }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn texture_names() {
        for t in ["Body_Diffuse.jpg", "HairLightMap.png", "face_normalmap.png", "x_MaterialMap.jpg", "Texture01.png", "Face_d.jpg",
            "Face_N.png", "Textures/Velina.jpg", "tex/a.png", "a.dds"] {
            assert!(looks_like_texture(t), "{t}");
        }
        for p in ["preview.jpg", "Velina.png", "screenshot_1.jpg", "dress.png", "Ellen_dn.png"] {
            assert!(!looks_like_texture(p), "{p}");
        }
        assert!(is_preview_name("Preview.JPG"));
        assert!(!is_preview_name("preview.dds"));
        assert_eq!(ext_for_type("image/jpeg; charset=binary"), Some("jpg"));
        assert_eq!(ext_for_type("text/html"), None);
    }

    #[test]
    fn root_picture_skips_what_the_ini_loads() {
        let dir = std::env::temp_dir().join(format!("gachamod-test-previews-{}-{}", std::process::id(), crate::library::new_id()));
        std::fs::create_dir_all(dir.join("b")).unwrap();
        std::fs::write(dir.join("b/mod.ini"), "[ResourceBody]\nfilename = ..\\Velina.jpg ; the body\n[ResourceX]\nFileName=\"Cover.png\"\n").unwrap();
        let files: Vec<String> = ["Velina.jpg", "Body_Diffuse.png", "Real shot.png", "mod.ini"].iter().map(|s| s.to_string()).collect();
        assert!(ini_referenced(&dir).contains("velina.jpg"));
        assert_eq!(root_picture(&dir, &files, |_| false).as_deref(), Some("Real shot.png"));
        assert_eq!(root_picture(&dir, &files[..2], |_| false), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn nested_picture_finds_a_cover_in_a_subfolder() {
        let dir = std::env::temp_dir().join(format!("gachamod-test-nested-{}-{}", std::process::id(), crate::library::new_id()));
        for d in ["Velina/Textures", "Velina/Shots", "DISABLED_old", "Velina/Body"] { std::fs::create_dir_all(dir.join(d)).unwrap(); }
        for f in ["Velina/Textures/Body.png", "Velina/Body/Skin.jpg", "DISABLED_old/preview.png", "Velina/Shots/a.jpg", "Velina/Shots/preview.webp"] {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        std::fs::write(dir.join("Velina/mod.ini"), "[ResourceSkin]\nfilename = Body\\Skin.jpg\n").unwrap();
        let nested = |dir: &Path| nested_picture(dir, &Listing::whole(dir));
        assert_eq!(nested(&dir).as_deref(), Some("Velina/Shots/preview.webp"));
        std::fs::remove_file(dir.join("Velina/Shots/preview.webp")).unwrap();
        assert_eq!(nested(&dir).as_deref(), Some("Velina/Shots/a.jpg"));
        std::fs::remove_file(dir.join("Velina/Shots/a.jpg")).unwrap();
        assert_eq!(nested(&dir), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
