//! Share codes: a link list as one line of text, copied and pasted with one click. A pasted code becomes a .gmod
//! file in the cache, so it opens in the import window and is checked like one. Owner: MODTOOLS area.

use super::*;
use base64::engine::general_purpose::STANDARD_NO_PAD;
use base64::Engine;
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};

/// Letters, digits, "+" and "/" only after it: chat apps leave those as they are.
pub const PREFIX: &str = "GM1-";
/// The longest pasted text that is looked through, and the biggest list a code may unpack to.
const MAX_TEXT: usize = 2 * 1024 * 1024;
const MAX_LIST: u64 = 16 * 1024 * 1024;

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShareCode {
    pub code: String,
    /// Mods the code brings, and those it can't: they have no GameBanana link.
    pub mods: u32,
    pub unlinked: u32,
    /// The first few of those, by name.
    pub unlinked_names: Vec<String>,
    pub profiles: u32,
}

/// The code for what `req` picks. Its `files` and `dest` don't count: a code holds links and settings only.
pub fn make(db: &Shared, req: &ExportRequest) -> Result<ShareCode> {
    go();
    let Contents { mut manifest, res, .. } = collect(db, req, "links")?;
    if res.mods > 0 && res.links == 0 {
        return Err(Error::Invalid("None of these mods have a GameBanana link, so a code can't bring them. Share them as a .gmod file instead".into()));
    }
    bare(&mut manifest);
    let unlinked_names = manifest.games.iter().flat_map(|g| &g.mods).filter(|m| m.link().is_none()).take(4).map(PackedMod::name).collect();
    let mut z = ZlibEncoder::new(Vec::new(), Compression::best());
    z.write_all(&serde_json::to_vec(&manifest)?)?;
    let code = format!("{PREFIX}{}", STANDARD_NO_PAD.encode(z.finish()?));
    Ok(ShareCode { code, mods: res.links, unlinked: res.mods - res.links, unlinked_names, profiles: res.profiles })
}

/// Take out what a code never holds: files, pictures and paths. Also from one somebody else wrote, so it can't name a
/// file or a server of its own.
fn bare(manifest: &mut Manifest) {
    for g in &mut manifest.games {
        for pm in &mut g.mods {
            pm.dir.clear();
            pm.picture.clear();
            (pm.size, pm.files) = (0, 0);
            let s = &mut pm.sidecar;
            (s.preview, s.custom_preview, s.installed_at) = (None, None, 0);
            s.preview_backups.clear();
            if let Some(src) = s.source.as_mut() { src.url.clear(); }
        }
        for p in &mut g.profiles {
            p.banner = p.banner.take().filter(|b| gb_image(b));
            p.icon = p.icon.take().filter(|i| !i.trim().starts_with("img:"));
        }
    }
}

fn unpack(text: &str) -> Option<Vec<u8>> {
    let packed = STANDARD_NO_PAD.decode(text.trim_end_matches('=')).ok()?;
    let mut out = Vec::new();
    ZlibDecoder::new(&packed[..]).take(MAX_LIST + 1).read_to_end(&mut out).ok()?;
    (out.len() as u64 <= MAX_LIST).then_some(out)
}

/// The list in the first code in `text`, which may have words around it and line breaks a chat put inside it.
fn read(text: &str) -> Result<Manifest> {
    if text.len() > MAX_TEXT { return Err(Error::Invalid("There's no share code in what you copied".into())); }
    let Some(at) = text.find(PREFIX) else { return Err(Error::Invalid("There's no share code in what you copied".into())) };
    let damaged = || Error::Invalid("This share code isn't complete. Copy all of it, then paste again".into());
    let mut joined = String::new();
    let mut list = None;
    for word in text[at + PREFIX.len()..].split_whitespace().take(2000) {
        let run = word.find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '='))).unwrap_or(word.len());
        joined.push_str(&word[..run]);
        list = unpack(&joined);
        if list.is_some() || run < word.len() { break; }
    }
    let manifest: Manifest = serde_json::from_slice(&list.ok_or_else(damaged)?).map_err(|_| damaged())?;
    if manifest.format > FORMAT { return Err(Error::Invalid("This share code was made by a newer gachamod. Update gachamod, then paste it again".into())); }
    if manifest.format == 0 || manifest.games.is_empty() { return Err(damaged()); }
    Ok(manifest)
}

/// Turn the code in `text` into a .gmod file in the cache, and say where it is.
pub fn open(data_dir: &Path, text: &str) -> Result<PathBuf> {
    let mut manifest = read(text)?;
    bare(&mut manifest);
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    std::hash::Hash::hash(&serde_json::to_vec(&manifest)?, &mut hash);
    let dest = data_dir.join("cache").join("packs").join("codes").join(format!("{:016x}.{EXTENSION}", std::hash::Hasher::finish(&hash)));
    write_pack(&dest, &manifest, &[], &[], &|_, _| {})?;
    Ok(dest)
}

/// Another program may hold the clipboard for a moment. `owner`: the window whose text it becomes, 0 to only read.
#[cfg(windows)]
fn open_clipboard(owner: isize) -> bool {
    use windows_sys::Win32::System::DataExchange::OpenClipboard;
    (0..20).any(|i| {
        if i > 0 { std::thread::sleep(Duration::from_millis(10)); }
        unsafe { OpenClipboard(owner as _) != 0 }
    })
}

#[cfg(windows)]
const UNICODE_TEXT: u32 = 13;

/// The text on the clipboard. Only `open` reads it: what else was copied never reaches the window or a command line.
#[cfg(windows)]
pub fn clipboard_text() -> Result<String> {
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, GetClipboardData};
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    if !open_clipboard(0) { return Err(Error::Conflict("Couldn't read the clipboard. Try again".into())); }
    let text = unsafe {
        let data = GetClipboardData(UNICODE_TEXT);
        let at = if data.is_null() { std::ptr::null() } else { GlobalLock(data) as *const u16 };
        if at.is_null() {
            String::new()
        } else {
            let all = std::slice::from_raw_parts(at, (GlobalSize(data) / 2).min(MAX_TEXT + 1));
            let text = String::from_utf16_lossy(&all[..all.iter().position(|&c| c == 0).unwrap_or(all.len())]);
            GlobalUnlock(data);
            text
        }
    };
    unsafe { CloseClipboard() };
    Ok(text)
}

/// Put a code on the clipboard from the app itself: the window may not any more once it has waited for the code.
#[cfg(windows)]
pub fn set_clipboard_text(owner: isize, text: &str) -> Result<()> {
    use windows_sys::Win32::Foundation::GlobalFree;
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, SetClipboardData};
    use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let failed = || Error::Conflict("Couldn't copy to the clipboard".into());
    if !open_clipboard(owner) { return Err(failed()); }
    let done = unsafe {
        let data = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2);
        let at = if data.is_null() { std::ptr::null_mut() } else { GlobalLock(data) as *mut u16 };
        let mut done = false;
        if !at.is_null() {
            std::ptr::copy_nonoverlapping(wide.as_ptr(), at, wide.len());
            GlobalUnlock(data);
            done = EmptyClipboard() != 0 && !SetClipboardData(UNICODE_TEXT, data).is_null();
        }
        // the clipboard owns it only once it took it
        if !done && !data.is_null() { GlobalFree(data); }
        CloseClipboard();
        done
    };
    if done { Ok(()) } else { Err(failed()) }
}

/// Elsewhere the window reads and writes the clipboard.
#[cfg(not(windows))]
pub fn clipboard_text() -> Result<String> { Err(Error::Invalid("Couldn't read the clipboard. Try again".into())) }
