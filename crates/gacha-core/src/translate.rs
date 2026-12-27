//! The language files for translating mod pages (src/lib/translate.ts): Mozilla's, the ones Firefox translates pages with.
//! Its public settings server lists them; each is loaded once from Mozilla's file server when a page needs it, checked
//! against the list's sha256, unpacked and kept in the cache. The texts themselves never come here or leave the PC.
//! Owner: BROWSE area.
use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const LIST: &str = "https://firefox.settings.services.mozilla.com/v1/buckets/main/collections/translations-models-v2/records";
const FILES: &str = "https://firefox-settings-attachments.cdn.mozilla.net/";
/// The files' format the translator in the window reads. A list with only newer ones needs a newer gachamod.
const FORMAT: u32 = 3;
const LIST_DAYS: u64 = 7;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Record { name: String, version: String, file_type: String, source_language: String, target_language: String, decompressed_hash: String, attachment: Attachment }
#[derive(Debug, Clone, Deserialize)]
struct Attachment { hash: String, size: u64, location: String }
#[derive(Deserialize)]
struct List { data: Vec<serde_json::Value> }

/// A language file that is here.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Ready {
    pub kind: String,
    /// The model's kind of numbers, which the translator has to know.
    pub alpha: bool,
}

/// "zh-Hans": letters and a dash, so it can be part of a path.
fn code(l: &str) -> Result<&str> {
    let ok = (2..=8).contains(&l.len()) && l.chars().all(|c| c.is_ascii_alphabetic() || c == '-');
    ok.then_some(l).ok_or_else(|| Error::Invalid(format!("{l} isn't a language")))
}
const KINDS: [&str; 5] = ["model", "lex", "vocab", "srcvocab", "trgvocab"];

fn home(data_dir: &Path) -> PathBuf { data_dir.join("cache").join("translate") }

/// "3.1" as numbers. Versions that are being tried out ("3.0a1") don't count.
fn version(v: &str) -> Option<(u32, u32)> { let (a, b) = v.split_once('.')?; Some((a.parse().ok()?, b.parse().ok()?)) }

/// The newest whole set for a pair in the format this gachamod reads.
fn pick(list: &str, from: &str, to: &str) -> Vec<Record> {
    let all: Vec<Record> = serde_json::from_str::<List>(list).map(|l| l.data).unwrap_or_default().into_iter()
        .filter_map(|v| serde_json::from_value::<Record>(v).ok())
        .filter(|r| r.source_language == from && r.target_language == to && KINDS.contains(&r.file_type.as_str())).collect();
    let mut versions: Vec<(u32, u32)> = all.iter().filter_map(|r| version(&r.version)).filter(|v| v.0 == FORMAT).collect();
    versions.sort_unstable();
    versions.dedup();
    versions.into_iter().rev().map(|v| all.iter().filter(|r| version(&r.version) == Some(v)).cloned().collect::<Vec<_>>())
        .find(|set| { let has = |k: &str| set.iter().any(|r| r.file_type == k); has("model") && (has("vocab") || has("srcvocab") && has("trgvocab")) })
        .unwrap_or_default()
}

fn young(p: &Path, days: u64) -> bool {
    std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok()).is_some_and(|d| d < Duration::from_secs(days * 86400))
}

/// Mozilla's list: the one kept while it is a week old at most, and any when Mozilla can't be reached.
async fn list(http: &reqwest::Client, dir: &Path) -> Result<String> {
    let at = dir.join("list.json");
    let kept = std::fs::read_to_string(&at).ok();
    if let Some(k) = kept.as_ref().filter(|_| young(&at, LIST_DAYS)) { return Ok(k.clone()); }
    let fresh = async { http.get(LIST).send().await?.error_for_status()?.text().await }.await;
    match (fresh, kept) {
        (Ok(t), _) => { std::fs::create_dir_all(dir)?; std::fs::write(&at, &t)?; Ok(t) }
        (Err(_), Some(k)) => Ok(k),
        (Err(e), None) => Err(e.into()),
    }
}

fn hash(b: &[u8]) -> String { hex::encode(Sha256::digest(b)) }

/// The files to translate `from` one language `to` another, loaded if they aren't here yet. `progress`: bytes so far and in all.
pub async fn get(http: &reqwest::Client, data_dir: &Path, from: &str, to: &str, progress: impl Fn(u64, u64) + Send + Sync) -> Result<Vec<Ready>> {
    let (from, to, root) = (code(from)?, code(to)?, home(data_dir));
    let set = pick(&list(http, &root).await?, from, to);
    if set.is_empty() { return Err(Error::Invalid(format!("Mozilla has no files to translate {from} to {to}"))); }
    let dir = root.join(format!("{from}-{to}"));
    std::fs::create_dir_all(&dir)?;
    // a file is named by what's in it, so a newer set's never passes for the old one
    let name = |r: &Record| format!("{}-{}.bin", r.file_type, r.decompressed_hash.get(..16).unwrap_or(&r.decompressed_hash));
    let missing: Vec<&Record> = set.iter().filter(|r| !dir.join(name(r)).is_file()).collect();
    let all: u64 = missing.iter().map(|r| r.attachment.size).sum();
    let mut done = 0;
    for r in missing {
        progress(done, all);
        let mut answer = http.get(format!("{FILES}{}", r.attachment.location)).send().await?.error_for_status()?;
        let mut packed = Vec::with_capacity(r.attachment.size as usize);
        while let Some(part) = answer.chunk().await? {
            packed.extend_from_slice(&part);
            done += part.len() as u64;
            progress(done, all);
        }
        let bad = || Error::Invalid(format!("{} arrived damaged. Try again", r.name));
        if hash(&packed) != r.attachment.hash { return Err(bad()); }
        let (want, part, whole) = (r.decompressed_hash.clone(), dir.join(format!("{}.part", r.file_type)), dir.join(name(r)));
        let ok = tokio::task::spawn_blocking(move || -> Result<bool> {
            let plain = zstd::decode_all(&packed[..])?;
            if hash(&plain) != want { return Ok(false); }
            std::fs::write(&part, plain)?;
            std::fs::rename(&part, &whole)?;
            Ok(true)
        }).await.map_err(|e| Error::Invalid(e.to_string()))??;
        if !ok { return Err(bad()); }
    }
    // what an older set left
    let keep: Vec<String> = set.iter().map(name).collect();
    for e in std::fs::read_dir(&dir)?.flatten() { if !keep.iter().any(|k| e.file_name().to_string_lossy() == *k) { let _ = std::fs::remove_file(e.path()); } }
    Ok(set.iter().map(|r| Ready { kind: r.file_type.clone(), alpha: !r.name.ends_with("intgemm8.bin") }).collect())
}

/// A language file's bytes, after `get`.
pub fn file(data_dir: &Path, from: &str, to: &str, kind: &str) -> Result<Vec<u8>> {
    if !KINDS.contains(&kind) { return Err(Error::Invalid(format!("{kind} isn't a language file"))); }
    let dir = home(data_dir).join(format!("{}-{}", code(from)?, code(to)?));
    let at = std::fs::read_dir(&dir)?.flatten().map(|e| e.path()).find(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&format!("{kind}-"))))
        .ok_or_else(|| Error::NotSetUp("A language file isn't there anymore".into()))?;
    Ok(std::fs::read(at)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(from: &str, to: &str, version: &str, kind: &str) -> String {
        format!(r#"{{"name":"{kind}.{from}{to}.bin","version":"{version}","fileType":"{kind}","sourceLanguage":"{from}","targetLanguage":"{to}","decompressedHash":"{version}{kind}","attachment":{{"hash":"h","size":3,"location":"a/b.zst"}}}}"#)
    }
    fn listed(r: &[String]) -> String { format!(r#"{{"data":[{},{{"name":"something else"}}]}}"#, r.join(",")) }

    #[test]
    fn the_newest_whole_set_in_this_format() {
        let l = listed(&["model", "lex", "vocab"].iter().flat_map(|k| ["3.0", "3.1", "4.0", "3.2a1"].map(|v| record("ja", "en", v, k))).chain([record("ja", "en", "3.9", "model")]).collect::<Vec<_>>());
        let set = pick(&l, "ja", "en");
        assert_eq!(set.len(), 3);
        assert!(set.iter().all(|r| r.version == "3.1"), "not one without its vocabulary, being tried out, or in a newer format: {set:?}");
        assert!(pick(&l, "en", "ja").is_empty() && pick("nonsense", "ja", "en").is_empty());
        let two = listed(&["model", "srcvocab", "trgvocab"].map(|k| record("zh-Hant", "en", "3.0", k)));
        assert_eq!(pick(&two, "zh-Hant", "en").len(), 3);
    }

    #[test]
    fn nothing_outside_its_folder() {
        for l in ["..", "zh/..", "a", "", "C:\\x", "toolonglanguage"] { assert!(code(l).is_err(), "{l}"); }
        assert!(code("zh-Hans").is_ok());
        let d = tempfile::tempdir().unwrap();
        assert!(file(d.path(), "zh-Hans", "en", "../../gachamod").is_err());
    }

    /// From Mozilla's real server (a few MB): cargo test translate::tests::from_mozilla -- --ignored
    #[tokio::test]
    #[ignore]
    async fn from_mozilla() {
        let d = tempfile::tempdir().unwrap();
        let (http, last) = (crate::http_client().unwrap(), std::sync::Mutex::new((0, 0)));
        let got = get(&http, d.path(), "id", "en", |a, b| *last.lock().unwrap() = (a, b)).await.unwrap();
        assert!(got.iter().any(|r| r.kind == "model") && { let l = *last.lock().unwrap(); l.0 == l.1 && l.1 > 5_000_000 });
        for r in &got { assert!(file(d.path(), "id", "en", &r.kind).unwrap().len() > 100_000); }
        let again = std::sync::atomic::AtomicBool::new(false);
        assert_eq!(get(&http, d.path(), "id", "en", |_, _| again.store(true, std::sync::atomic::Ordering::Relaxed)).await.unwrap(), got);
        assert!(!again.into_inner(), "loaded once");
    }
}
