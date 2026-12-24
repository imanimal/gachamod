//! GameBanana details for a link list's downloads: which file to get (the shared one while GameBanana still has it,
//! else the mod's newest), its size, checksum and pictures. One Mod/Multi call per 50 mods (docs/research.md 2.5).

use crate::queue::QueueRequest;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::time::Duration;

const GB: &str = "https://gamebanana.com/apiv11";

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct RemoteFile { pub id: u64, pub name: String, pub size: u64, pub md5: Option<String>, pub added: i64, pub archived: bool, pub about: String }

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct RemoteMod { pub id: u64, pub files: Vec<RemoteFile>, pub thumb: Option<String>, pub image: Option<String>, pub text: String }

fn num(v: &Value) -> Option<u64> { v.as_u64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())) }
fn text(v: &Value) -> Option<String> { v.as_str().map(str::trim).filter(|s| !s.is_empty()).map(String::from) }

/// The mods in a Mod/Multi answer (`_idRow`, `_aFiles`, `_aPreviewMedia`). None when it isn't a list (an error).
pub(crate) fn parse_multi(json: &str) -> Option<Vec<RemoteMod>> {
    let Ok(Value::Array(list)) = serde_json::from_str::<Value>(json) else { return None };
    Some(list.iter().filter_map(|m| {
        let id = num(&m["_idRow"])?;
        let files = m["_aFiles"].as_array().map(|fs| fs.iter().filter_map(|f| Some(RemoteFile {
            id: num(&f["_idRow"])?,
            name: text(&f["_sFile"]).unwrap_or_default(),
            size: num(&f["_nFilesize"]).unwrap_or(0),
            md5: text(&f["_sMd5Checksum"]),
            added: num(&f["_tsDateAdded"]).unwrap_or(0) as i64,
            archived: f["_bIsArchived"].as_bool().unwrap_or(false),
            about: text(&f["_sDescription"]).unwrap_or_default(),
        })).collect()).unwrap_or_default();
        let img = &m["_aPreviewMedia"]["_aImages"][0];
        let base = text(&img["_sBaseUrl"]).filter(|b| b.starts_with("https://"));
        let at = |k: &str| base.as_ref().zip(text(&img[k])).map(|(b, f)| format!("{b}/{f}"));
        Some(RemoteMod { id, files, text: text(&m["_sText"]).unwrap_or_default(), thumb: at("_sFile220").or_else(|| at("_sFile")), image: at("_sFile530").or_else(|| at("_sFile")) })
    }).collect())
}

/// Passwords a page gives for its archives ("password: x", "password is x", "解压密码x"), as `passwordsIn` in
/// src/lib/gamebanana.ts reads them for a download from its page. Tried only on an archive that asks for one.
pub(crate) fn passwords_in(html: &str) -> Vec<String> {
    const WORDS: [&str; 11] = ["password", "pass word", "passcode", "解压码", "密码", "密碼", "パスワード", "비밀번호", "пароль", "contraseña", "senha"];
    let mut plain = String::with_capacity(html.len());
    let mut tag = false;
    for c in html.replace("&nbsp;", " ").chars() {
        match c { '<' => { tag = true; plain.push('\n'); } '>' if tag => tag = false, _ if !tag => plain.push(c), _ => {} }
    }
    // one lowercase letter per letter, so places in both are the same
    let (text, low): (Vec<char>, Vec<char>) = plain.chars().map(|c| (c, c.to_lowercase().next().unwrap_or(c))).unzip();
    let starts = |at: usize, w: &str| w.chars().enumerate().all(|(i, c)| low.get(at + i) == Some(&c));
    let skip = |mut at: usize| { while matches!(text.get(at), Some(' ' | '\t')) { at += 1; } at };
    let mut out: Vec<String> = Vec::new();
    for at in 0..text.len() {
        let Some(w) = WORDS.iter().find(|w| starts(at, w)) else { continue };
        if w.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == 'п') && at > 0 && low[at - 1].is_alphanumeric() { continue; }
        let mut i = skip(at + w.chars().count());
        for link in ["is", "es", "为", "為", "是", "=", ":", "："] {
            let end = i + link.chars().count();
            if starts(i, link) && !(link.is_ascii() && link.len() == 2 && low.get(end).is_some_and(|c| c.is_alphanumeric())) { i = skip(end); break; }
        }
        if matches!(text.get(i), Some('"' | '\'' | '“' | '「')) { i += 1; }
        let part = |c: char| c.is_alphanumeric() || "_@#$%^&*+!?-".contains(c);
        let found: String = text[i..].iter().enumerate().take_while(|(k, c)| *k < 41 && (part(**c) || *k > 0 && **c == '.')).map(|(_, c)| *c).collect();
        if found.chars().count() < 2 { continue; }
        let found = found.trim_end_matches(['.', '!', '?']).to_string();
        if !found.is_empty() && !out.contains(&found) { out.push(found); }
    }
    out.truncate(6);
    out
}

/// The file to download: the shared one when it is still there (archived files too), else a live file with the same
/// name, the only live file, or the newest live file. The bool is true when it isn't the shared file.
fn pick_file<'a>(m: &'a RemoteMod, file_id: u64, file_name: &str) -> Option<(&'a RemoteFile, bool)> {
    if file_id > 0 { if let Some(f) = m.files.iter().find(|f| f.id == file_id) { return Some((f, false)); } }
    let live: Vec<&RemoteFile> = m.files.iter().filter(|f| !f.archived).collect();
    let pick = live.iter().find(|f| !file_name.is_empty() && f.name.eq_ignore_ascii_case(file_name)).copied()
        .or_else(|| (live.len() == 1).then(|| live[0]))
        .or_else(|| live.iter().max_by_key(|f| (f.added, f.id)).copied())?;
    Some((pick, file_id > 0))
}

/// Fill in the requests from what GameBanana said. `unknown` holds mod ids GameBanana couldn't be asked about
/// (offline): those keep their shared file when they have one. Requests that can't be downloaded are dropped, and the
/// notes say which.
pub(crate) fn apply(reqs: &mut Vec<QueueRequest>, info: &HashMap<u64, RemoteMod>, unknown: &HashSet<u64>) -> Vec<String> {
    let (mut gone, mut offline, mut newer) = (Vec::new(), Vec::new(), 0);
    reqs.retain_mut(|r| {
        let name = r.meta.name.clone().unwrap_or_else(|| format!("mod {}", r.gb_mod_id));
        let Some(m) = info.get(&r.gb_mod_id) else {
            if unknown.contains(&r.gb_mod_id) && r.file_id > 0 { return true; }
            if unknown.contains(&r.gb_mod_id) { offline.push(name); } else { gone.push(name); }
            return false;
        };
        let Some((f, other)) = pick_file(m, r.file_id, &r.file_name) else { gone.push(name); return false };
        if other { newer += 1; }
        r.file_id = f.id;
        r.url = format!("https://gamebanana.com/dl/{}", f.id);
        r.file_name = f.name.clone();
        r.size = f.size;
        r.md5 = f.md5.clone();
        r.meta.passwords = passwords_in(&format!("{}\n{}", f.about, m.text));
        if let Some(src) = r.meta.source.as_mut() {
            src.file_id = Some(f.id);
            src.file_name = Some(f.name.clone());
            if f.added > 0 { src.remote_updated = Some(f.added); }
        }
        if r.thumb.is_none() { r.thumb = m.thumb.clone(); }
        if r.meta.preview_url.is_none() { r.meta.preview_url = m.image.clone(); }
        true
    });
    // files that are gone can both come down to the page's newest one: that is one download for all their mods
    for r in std::mem::take(reqs) { super::add_request(reqs, r); }
    let list = |v: &[String]| if v.len() > 3 { format!("{}, and {} more", v[..3].join(", "), v.len() - 3) } else { v.join(", ") };
    let mut notes = Vec::new();
    if newer > 0 {
        notes.push(if newer == 1 { "1 shared file isn't on GameBanana anymore, so gachamod got the mod's newest file".into() }
            else { format!("{newer} shared files aren't on GameBanana anymore, so gachamod got each mod's newest file") });
    }
    if !gone.is_empty() { notes.push(format!("GameBanana doesn't have {} anymore", list(&gone))); }
    if !offline.is_empty() { notes.push(format!("Couldn't reach GameBanana for {}. Open the file again later to get them", list(&offline))); }
    notes
}

/// Look up every request's mod on GameBanana and fill in the file to download. Returns notes for a toast.
pub async fn resolve(http: &reqwest::Client, reqs: &mut Vec<QueueRequest>) -> Vec<String> {
    let mut ids: Vec<u64> = reqs.iter().map(|r| r.gb_mod_id).filter(|&id| id > 0).collect();
    ids.sort_unstable();
    ids.dedup();
    let mut info = HashMap::new();
    let mut unknown = HashSet::new();
    for chunk in ids.chunks(50) {
        let csv = chunk.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
        let url = format!("{GB}/Mod/Multi?_csvRowIds={csv}&_csvProperties=_idRow,_aFiles,_aPreviewMedia,_sText");
        let body = match http.get(&url).timeout(Duration::from_secs(20)).send().await {
            Ok(r) if r.status().is_success() => r.text().await.ok(),
            _ => None,
        };
        match body.as_deref().and_then(parse_multi) {
            Some(list) => for m in list { info.insert(m.id, m); },
            None => unknown.extend(chunk.iter().copied()),
        }
    }
    apply(reqs, &info, &unknown)
}
