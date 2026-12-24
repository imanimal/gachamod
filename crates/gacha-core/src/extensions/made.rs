//! Extensions made in the app: the AI helper's answer, or one pasted from any chatbot, as `{ files: { path: text } }` or a
//! zip. The files go through the same checks as every package, and a few more for what would fail without a word once the
//! page runs (`page_faults`), so the maker hears it at once and can send it back. A made package lives in
//! `<data>/extensions/.made/<id>/`, linked like a folder someone develops in, and is off until the player said yes to what
//! it asks for. Changing one keeps the version before in the trash for Undo. What the player asked for is kept beside it
//! (`<id>.chat.json`), so a change made weeks later still knows it. Owner: EXTENSIONS area.

use super::{bad, dir_of, entry, new_staging, now_ms, read_manifest, root, save_states, states, trash_root, unpack, valid_id,
    InstallResult, Installed, Manifest, State, MANIFEST, MAX_FILES, MAX_UNPACKED};
use crate::archive::safe_relative;
use crate::db::{self, Db};
use crate::error::{Error, Result};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// What a page can be made of, as text.
const TEXT: &[&str] = &["html", "htm", "js", "mjs", "css", "json", "txt", "md", "svg"];
/// The rest a page can load, only from a zip.
const BYTES: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "avif", "woff2", "woff", "ttf", "otf", "mp3", "ogg", "mp4", "webm"];
/// Wishes kept for a package, newest last.
const WISHES: usize = 20;
/// Text handed back for a change, all files together.
const MAX_SOURCE: usize = 400 * 1024;

pub(super) fn made_root(data_dir: &Path) -> PathBuf { root(data_dir).join(".made") }
pub(super) fn made_trash(data_dir: &Path) -> PathBuf { trash_root(data_dir).join(".made") }
fn chat_path(data_dir: &Path, id: &str) -> PathBuf { made_root(data_dir).join(format!("{id}.chat.json")) }

pub(super) fn is_made(data_dir: &Path, st: Option<&State>) -> bool {
    st.and_then(|s| s.path.as_ref()).is_some_and(|p| Path::new(p).starts_with(made_root(data_dir)))
}

/// Where an answer comes from.
pub enum Answer<'a> {
    /// Each file's path in the package and its text.
    Files(&'a BTreeMap<String, String>),
    Zip(&'a Path),
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Made {
    pub extension: Installed,
    /// The version this one replaced, in the trash: `restore` puts it back.
    pub replaced: Option<String>,
}

fn ext_of(p: &Path) -> String { p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase() }

/// The answer's files in `dest`, all of them or none. Returns the folder that holds `extension.json`.
fn lay_out(answer: &Answer, dest: &Path) -> Result<PathBuf> {
    match answer {
        Answer::Files(files) => {
            if files.is_empty() { return Err(bad("The answer has no files")); }
            if files.len() > MAX_FILES || files.values().map(|t| t.len() as u64).sum::<u64>() > MAX_UNPACKED {
                return Err(bad("The answer is too big for a package (2000 files, 64 MB)"));
            }
            for (name, text) in files.iter() {
                let rel = safe_relative(name).ok_or_else(|| bad(format!("\"{name}\" isn't a path inside the package")))?;
                let ext = ext_of(&rel);
                if BYTES.contains(&ext.as_str()) { return Err(bad(format!("\"{name}\" can't be sent as text. Draw pictures as .svg files"))); }
                if !TEXT.contains(&ext.as_str()) { return Err(bad(format!("A package can't have \"{name}\". Text files can be .{}", TEXT.join(", .")))); }
                let to = dest.join(rel);
                if let Some(p) = to.parent() { fs::create_dir_all(p)?; }
                fs::write(to, text)?;
            }
            if !dest.join(MANIFEST).is_file() { return Err(bad(format!("There's no {MANIFEST} in the answer"))); }
            Ok(dest.to_path_buf())
        }
        Answer::Zip(path) => {
            let dir = unpack(path, dest)?;
            // `unpack` leaves unsafe names out, which is fine for a package someone checked. Here the maker hears it
            let mut z = zip::ZipArchive::new(fs::File::open(path)?).map_err(|e| bad(format!("The package is damaged ({e})")))?;
            for i in 0..z.len() {
                let f = z.by_index(i).map_err(|e| bad(format!("The package is damaged ({e})")))?;
                if !f.is_file() || f.name().starts_with("__MACOSX/") || f.name().ends_with(".DS_Store") { continue; }
                let rel = safe_relative(f.name()).ok_or_else(|| bad(format!("\"{}\" isn't a path inside the package", f.name())))?;
                let ext = ext_of(&rel);
                if !TEXT.contains(&ext.as_str()) && !BYTES.contains(&ext.as_str()) && rel.file_name().is_none_or(|n| n != "LICENSE") {
                    return Err(bad(format!("A package can't have \"{}\"", f.name())));
                }
            }
            Ok(dir)
        }
    }
}

/// A tag of a page: its name, attributes (names in lower case) and, for a script, the text up to its end.
struct Tag { name: String, attrs: Vec<(String, String)>, text: String }

/// The tags of an HTML file, comments left out. Enough to tell what a page loads, not a browser's parser.
fn tags(html: &str) -> Vec<Tag> {
    let mut out: Vec<Tag> = Vec::new();
    let mut rest = html;
    while let Some(i) = rest.find('<') {
        rest = &rest[i + 1..];
        if let Some(c) = rest.strip_prefix("!--") { rest = c.find("-->").map_or("", |j| &c[j + 3..]); continue; }
        let end = rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '-').unwrap_or(rest.len());
        let name = rest[..end].to_ascii_lowercase();
        if name.is_empty() { continue; }
        rest = &rest[end..];
        let mut attrs = Vec::new();
        loop {
            rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
            if rest.is_empty() { break; }
            if let Some(r) = rest.strip_prefix('>') { rest = r; break; }
            let n = rest.find(|c: char| c.is_whitespace() || matches!(c, '=' | '>' | '/')).unwrap_or(rest.len()).max(rest.chars().next().map_or(1, char::len_utf8));
            let key = rest[..n].to_ascii_lowercase();
            rest = rest[n..].trim_start();
            let mut value = String::new();
            if let Some(r) = rest.strip_prefix('=') {
                let r = r.trim_start();
                let quote = r.chars().next().filter(|c| matches!(c, '"' | '\''));
                let (v, after) = match quote {
                    Some(q) => r[1..].split_once(q).unwrap_or((&r[1..], "")),
                    None => r.split_at(r.find(|c: char| c.is_whitespace() || c == '>').unwrap_or(r.len())),
                };
                value = v.trim().to_string();
                rest = after;
            }
            attrs.push((key, value));
        }
        let mut text = String::new();
        if name == "script" || name == "style" {
            let close = format!("</{name}");
            let at = rest.to_ascii_lowercase().find(&close).unwrap_or(rest.len());
            text = rest[..at].to_string();
            rest = &rest[at..];
        }
        out.push(Tag { name, attrs, text });
    }
    out
}

fn from_web(link: &str) -> bool { let l = link.to_ascii_lowercase(); l.starts_with("//") || l.starts_with("http:") || l.starts_with("https:") }

/// The starts of what an attribute like `onclick` can be on.
const EVENTS: &[&str] = &["click", "dblclick", "change", "input", "submit", "reset", "load", "error", "key", "mouse", "pointer", "touch", "focus", "blur", "scroll",
    "wheel", "drag", "drop", "toggle", "paste", "copy", "cut", "select", "context", "animation", "transition", "invalid", "resize", "message"];

/// What a page of the package would do that gachamod blocks without a word: scripts written in the page, `onclick=""`,
/// scripts and styles from the web, and files that aren't there.
fn page_faults(dir: &Path) -> Result<()> {
    for e in walkdir::WalkDir::new(dir).follow_links(false).sort_by_file_name() {
        let e = e.map_err(|e| bad(e.to_string()))?;
        if !e.file_type().is_file() || !matches!(ext_of(e.path()).as_str(), "html" | "htm") { continue; }
        let page = e.path().strip_prefix(dir).unwrap_or(e.path()).to_string_lossy().replace('\\', "/");
        let html = String::from_utf8_lossy(&fs::read(e.path())?).into_owned();
        for t in tags(&html) {
            let attr = |k: &str| t.attrs.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
            if let Some((on, _)) = t.attrs.iter().find(|(n, _)| n.strip_prefix("on").is_some_and(|e| EVENTS.iter().any(|x| e.starts_with(x)))) {
                return Err(bad(format!("{page} has {on}=\"...\" on a <{}>, which gachamod blocks. Use addEventListener in a .js file of the package", t.name)));
            }
            let kind = attr("type").unwrap_or("").to_ascii_lowercase();
            let runs = kind.is_empty() || kind == "module" || kind.contains("javascript");
            if t.name == "script" && runs && attr("src").is_none() && !t.text.trim().is_empty() {
                return Err(bad(format!("{page} has a script written in the page, which gachamod blocks. Put it in a .js file of the package and load it with <script src=\"...\"></script>")));
            }
            let loads = match t.name.as_str() {
                "script" => attr("src"),
                "link" if attr("rel").is_some_and(|r| r.eq_ignore_ascii_case("stylesheet")) => attr("href"),
                "img" => attr("src").filter(|s| !from_web(s)),
                _ => None,
            };
            let Some(link) = loads.filter(|l| !l.is_empty() && !l.starts_with("data:") && !l.starts_with("blob:")) else { continue };
            if from_web(link) { return Err(bad(format!("{page} loads {link} from the web, which gachamod blocks. Put the file in the package"))); }
            let rel = link.split(['?', '#']).next().unwrap_or("");
            let there = !rel.starts_with('/') && e.path().parent().is_some_and(|p| p.join(rel).is_file());
            if !there { return Err(bad(format!("{page} loads \"{link}\", which isn't in the package"))); }
        }
    }
    Ok(())
}

fn checked(dir: &Path) -> Result<Manifest> {
    let m = read_manifest(dir)?;
    page_faults(dir)?;
    Ok(m)
}

/// Check an answer without keeping it, for the preview.
pub fn look(data_dir: &Path, answer: &Answer) -> Result<Manifest> {
    let stage = new_staging(data_dir, "made")?;
    let m = lay_out(answer, &stage).and_then(|d| checked(&d));
    let _ = fs::remove_dir_all(&stage);
    m
}

/// `id`, or `id-2` and on when something else has it.
fn free_id(db: &Db, data_dir: &Path, id: &str) -> String {
    let st = states(db);
    let taken = |x: &str| root(data_dir).join(x).exists() || made_root(data_dir).join(x).exists() || st.get(x).is_some_and(|s| s.path.is_some());
    if !taken(id) { return id.to_string(); }
    (2..).map(|n| format!("{}-{n}", id[..id.len().min(36)].trim_end_matches('-'))).find(|x| !taken(x)).unwrap_or_default()
}

/// Write the package's id into its `extension.json`.
fn set_id(dir: &Path, id: &str) -> Result<()> {
    let p = dir.join(MANIFEST);
    let mut v: serde_json::Value = serde_json::from_str(fs::read_to_string(&p)?.trim_start_matches('\u{feff}'))?;
    v["id"] = id.into();
    fs::write(p, serde_json::to_vec_pretty(&v)?)?;
    Ok(())
}

/// Move a made package's folder to the trash. Returns the key.
fn put_away(data_dir: &Path, id: &str) -> Result<String> {
    let t = made_trash(data_dir);
    fs::create_dir_all(&t)?;
    let mut ms = now_ms();
    loop {
        let key = format!("{id}~{ms}");
        match crate::platform::rename_new(&made_root(data_dir).join(id), &t.join(&key)) {
            Ok(()) => return Ok(key),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => ms += 1,
            Err(e) => return Err(e.into()),
        }
    }
}

/// Keep an answer as a package. `same`: the made package it changes, which keeps its id, what the player said yes to and
/// the files an answer can't carry (pictures from a zip). `wish`: what they asked for.
pub fn make(db: &Db, data_dir: &Path, answer: &Answer, same: Option<&str>, wish: &str) -> Result<Made> {
    let mut st = states(db);
    if let Some(id) = same { if !is_made(data_dir, st.get(id)) { return Err(bad("That extension wasn't made here")); } }
    let stage = new_staging(data_dir, "made")?;
    let r = (|| {
        let dir = lay_out(answer, &stage)?;
        let m = checked(&dir)?;
        let id = match same { Some(id) => id.to_string(), None => free_id(db, data_dir, &m.id) };
        if m.id != id { set_id(&dir, &id)?; }
        let to = made_root(data_dir).join(&id);
        if same.is_some() {
            for e in walkdir::WalkDir::new(&to).follow_links(false).into_iter().flatten() {
                let Ok(rel) = e.path().strip_prefix(&to) else { continue };
                if !e.file_type().is_file() || !BYTES.contains(&ext_of(rel).as_str()) || dir.join(rel).exists() { continue; }
                if let Some(p) = dir.join(rel).parent() { fs::create_dir_all(p)?; }
                fs::copy(e.path(), dir.join(rel))?;
            }
        }
        fs::create_dir_all(made_root(data_dir))?;
        let replaced = if to.is_dir() { Some(put_away(data_dir, &id)?) } else { None };
        if let Err(e) = crate::platform::rename_new(&dir, &to) {
            if let Some(key) = &replaced { let _ = crate::platform::rename_new(&made_trash(data_dir).join(key), &to); }
            return Err(e.into());
        }
        let before = same.and_then(|id| st.get(id).cloned());
        let (agreed, taken) = before.map_or((Some(Vec::new()), Vec::new()), |s| (s.agreed, s.taken));
        st.insert(id.clone(), State { on: true, from: None, at: db::now(), path: Some(to.to_string_lossy().into_owned()), agreed, taken });
        save_states(db, &st)?;
        note_wish(data_dir, &id, wish, same.is_none());
        Ok(Made { extension: entry(data_dir, &id, st.get(&id)), replaced })
    })();
    let _ = fs::remove_dir_all(&stage);
    r
}

fn wishes(data_dir: &Path, id: &str) -> Vec<String> {
    fs::read_to_string(chat_path(data_dir, id)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn note_wish(data_dir: &Path, id: &str, wish: &str, fresh: bool) {
    let mut all = if fresh { Vec::new() } else { wishes(data_dir, id) };
    let wish: String = wish.trim().chars().take(4000).collect();
    if !wish.is_empty() { all.push(wish); }
    let from = all.len().saturating_sub(WISHES);
    // only what the next change is told about: a failed write loses nothing the player sees
    if let Ok(t) = serde_json::to_string(&all[from..]) { let _ = fs::write(chat_path(data_dir, id), t); }
}

/// A made package as it is now, for the prompt that changes it.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub files: BTreeMap<String, String>,
    /// Files that aren't text, which a change keeps.
    pub others: Vec<String>,
    /// What the player asked for so far, oldest first.
    pub wishes: Vec<String>,
}

pub fn source(db: &Db, data_dir: &Path, id: &str) -> Result<Source> {
    let st = states(db);
    if !valid_id(id) || !is_made(data_dir, st.get(id)) { return Err(bad("That extension wasn't made here")); }
    let dir = dir_of(data_dir, id, st.get(id));
    let mut out = Source { wishes: wishes(data_dir, id), ..Default::default() };
    let mut size = 0;
    for e in walkdir::WalkDir::new(&dir).follow_links(false).sort_by_file_name().into_iter().flatten().filter(|e| e.file_type().is_file()).take(MAX_FILES) {
        let name = e.path().strip_prefix(&dir).unwrap_or(e.path()).to_string_lossy().replace('\\', "/");
        let text = TEXT.contains(&ext_of(e.path()).as_str());
        if text { size += e.metadata().map_or(0, |m| m.len() as usize); }
        if text && size <= MAX_SOURCE {
            out.files.insert(name, String::from_utf8_lossy(&fs::read(e.path())?).into_owned());
        } else { out.others.push(name); }
    }
    Ok(out)
}

/// Remove a made package: its folder waits in the trash like any other. What the player said yes to stays with its state,
/// for `restore`.
pub(super) fn to_trash(db: &Db, data_dir: &Path, id: &str) -> Result<String> {
    let key = put_away(data_dir, id)?;
    let mut st = states(db);
    if let Some(s) = st.get_mut(id) { s.path = None; }
    save_states(db, &st)?;
    Ok(key)
}

pub(super) fn restore(db: &Db, data_dir: &Path, key: &str) -> Result<InstallResult> {
    let id = key.rsplit_once('~').map(|(id, _)| id).unwrap_or(key);
    let from = made_trash(data_dir).join(key);
    read_manifest(&from)?;
    if root(data_dir).join(id).is_dir() { return Err(Error::Conflict("Another extension has the same id now. Remove it first".into())); }
    let to = made_root(data_dir).join(id);
    fs::create_dir_all(made_root(data_dir))?;
    let replaced = if to.is_dir() { Some(put_away(data_dir, id)?) } else { None };
    crate::platform::rename_new(&from, &to)?;
    let mut st = states(db);
    let s = st.entry(id.to_string()).or_insert_with(|| State { on: true, at: db::now(), agreed: Some(Vec::new()), ..Default::default() });
    s.path = Some(to.to_string_lossy().into_owned());
    save_states(db, &st)?;
    Ok(InstallResult { extension: entry(data_dir, id, st.get(id)), replaced })
}
