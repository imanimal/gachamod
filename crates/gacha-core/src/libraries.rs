//! The libraries mods call into (RabbitFX, KatMatcapFX, KatJiggerPhysic): where one that is missing comes from. A mod names the namespace
//! it calls, and only a file whose inis declare that namespace, and that shows nothing in the game itself, is taken for it. Names only say
//! which files to open first. Looked through in this order: the mod's own page (authors put the library beside the mod), the library's
//! own page where it is known, the pages the mod's text links to, mods and tools, and what GameBanana's search finds. Owner: ONLINE area.

use crate::install::{self, InstallMeta};
use crate::model::ModSource;
use crate::queue::QueueRequest;
use crate::{ini, Result};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

const GB: &str = "https://gamebanana.com/apiv11";
/// Real ones have 8 KB (the middle one of 166) and nine in ten stay under 400 KB.
const MAX_SIZE: u64 = 12_000_000;
/// Files opened for one library on the pages somebody named, and among what a search found.
const MAX_OPENED: usize = 8;
/// A search that found nothing isn't made again by itself for this long.
const SEARCH_AGAIN: Duration = Duration::from_secs(1800);

/// The pages of libraries that have one, by name (`plain`) and game. Each was opened and each package read on 2026-12-26.
const PAGES: &[(&str, &str, u64)] = &[
    // caverabbit's RabbitFX is another file in every game
    ("rabbitfx", "zzz", 531649), ("rabbitfx", "hsr", 608041), ("rabbitfx", "ww", 527815), ("rabbitfx", "ef", 651557),
    // EFMI TTL, for see-through parts
    ("efmittl", "ef", 731292),
    // it has no page in this game, only copies beside skins, which the search can't find: the newest of them
    ("katfxmatcap", "ef", 736836),
];

/// What each GameBanana file declares when it is a library, once opened.
static OPENED: LazyLock<Mutex<HashMap<u64, Vec<String>>>> = LazyLock::new(Default::default);
static NOT_FOUND: LazyLock<Mutex<HashMap<(String, String), Instant>>> = LazyLock::new(Default::default);

fn lk<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Kind { Mod, Tool }

impl Kind {
    fn api(self) -> &'static str { if self == Kind::Mod { "Mod" } else { "Tool" } }
    fn path(self) -> &'static str { if self == Kind::Mod { "mods" } else { "tools" } }
}

#[derive(Debug, Clone, Default, PartialEq)]
struct File { id: u64, name: String, size: u64, md5: Option<String>, added: i64, archived: bool }

#[derive(Debug, Clone, PartialEq)]
struct Page { kind: Kind, id: u64, game: u64, name: String, by: Option<String>, text: String, files: Vec<File> }

fn num(v: &Value) -> Option<u64> { v.as_u64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())) }
fn text(v: &Value) -> Option<String> { v.as_str().map(str::trim).filter(|s| !s.is_empty()).map(String::from) }

fn parse_pages(kind: Kind, json: &str) -> Vec<Page> {
    let Ok(Value::Array(list)) = serde_json::from_str::<Value>(json) else { return Vec::new() };
    list.iter().filter_map(|p| Some(Page {
        kind, id: num(&p["_idRow"])?, game: num(&p["_aGame"]["_idRow"]).unwrap_or(0), name: text(&p["_sName"]).unwrap_or_default(), by: text(&p["_aSubmitter"]["_sName"]),
        // links in the list of requirements count like those in the text
        text: format!("{} {}", text(&p["_sText"]).unwrap_or_default(), p["_aRequirements"]).replace("\\/", "/"),
        files: p["_aFiles"].as_array().map(|fs| fs.iter().filter_map(|f| Some(File {
            id: num(&f["_idRow"])?, name: text(&f["_sFile"]).unwrap_or_default(), size: num(&f["_nFilesize"]).unwrap_or(0), md5: text(&f["_sMd5Checksum"]),
            added: num(&f["_tsDateAdded"]).unwrap_or(0) as i64, archived: f["_bIsArchived"].as_bool().unwrap_or(false),
        })).collect()).unwrap_or_default(),
    })).collect()
}

/// The GameBanana mods and tools a page links to, in the order it names them.
fn links(html: &str) -> Vec<(Kind, u64)> {
    let mut out = Vec::new();
    for (at, _) in html.match_indices("gamebanana.com/") {
        let rest = &html[at + "gamebanana.com/".len()..];
        let Some((kind, rest)) = [Kind::Mod, Kind::Tool].into_iter().find_map(|k| Some((k, rest.strip_prefix(k.path())?.strip_prefix('/')?))) else { continue };
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        if let Ok(id) = digits.parse() { if !out.contains(&(kind, id)) { out.push((kind, id)); } }
    }
    out
}

/// Letters and digits only, for "is this file or page called after the library".
fn plain(s: &str) -> String { s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect() }
fn last(ns: &str) -> &str { ns.trim_matches(['\\', '/']).rsplit(['\\', '/']).next().unwrap_or(ns) }

/// A page that is about the library itself, not about a mod that brings it along.
pub(crate) fn own_page(page: &str, ns: &str) -> bool { let n = plain(last(ns)); n.len() > 2 && plain(page).contains(&n) }

/// The files that could be it, the likeliest first: called like it, then the newest. `but`: the file the mod itself came from.
fn to_open<'a>(pages: &'a [Page], ns: &str, but: Option<u64>) -> Vec<(&'a Page, &'a File)> {
    let want = plain(last(ns));
    let mut out: Vec<(&Page, &File)> = pages.iter().flat_map(|p| p.files.iter().map(move |f| (p, f)))
        .filter(|(_, f)| Some(f.id) != but && f.size > 0 && f.size <= MAX_SIZE && [".zip", ".7z", ".rar"].iter().any(|x| f.name.to_ascii_lowercase().ends_with(x))).collect();
    out.sort_by_key(|(_, f)| (f.archived, !plain(&f.name).contains(&want), std::cmp::Reverse(f.added)));
    out
}

/// What the unpacked files declare, when they are a library and nothing else: no mesh or texture of a mod, and no program.
fn declares(dir: &Path) -> Vec<String> {
    let program = |p: &Path| p.extension().is_some_and(|e| ["exe", "dll", "bat", "cmd", "com", "scr", "ps1", "vbs", "js", "msi", "lnk", "jar", "asi"].iter().any(|x| e.eq_ignore_ascii_case(x)));
    if walkdir::WalkDir::new(dir).into_iter().flatten().any(|e| e.file_type().is_file() && program(e.path())) { return Vec::new(); }
    let facts = ini::quick_facts(dir);
    if facts.library(|_| true).is_none() { return Vec::new(); }
    facts.spaces.iter().map(|s| ini::norm_ns(s)).collect()
}

/// Download a file, look inside and throw it away again.
async fn open(http: &reqwest::Client, data: &Path, f: &File) -> Result<Vec<String>> {
    if let Some(known) = lk(&OPENED).get(&f.id) { return Ok(known.clone()); }
    let dir = data.join("downloads").join("libraries");
    let got = crate::download::download(http, &format!("https://gamebanana.com/dl/{}", f.id), &dir, &format!("{}-{}", f.id, f.name), None, |have, _| have <= MAX_SIZE * 2).await?;
    let (data, path) = (data.to_path_buf(), got.path.clone());
    let found = tokio::task::spawn_blocking(move || {
        let r = install::stage_with(&data, &path, &[]).map(|s| {
            let d = declares(&s);
            let _ = install::remove_scratch(&install::staging_root(&data), &s);
            d
        });
        let _ = install::remove_scratch(&data.join("downloads"), &path);
        r
    }).await.map_err(|e| crate::Error::Invalid(e.to_string()))?;
    // a damaged or locked one holds nothing gachamod could install
    let found = found.unwrap_or_default();
    lk(&OPENED).insert(f.id, found.clone());
    Ok(found)
}

async fn get(http: &reqwest::Client, url: &str) -> Option<String> {
    let r = http.get(url).timeout(Duration::from_secs(20)).send().await.ok()?;
    if !r.status().is_success() { return None; }
    r.text().await.ok()
}

async fn pages(http: &reqwest::Client, ids: &[(Kind, u64)], game: u64) -> Vec<Page> {
    let mut out = Vec::new();
    for kind in [Kind::Mod, Kind::Tool] {
        let csv: Vec<String> = ids.iter().filter(|(k, _)| *k == kind).map(|(_, i)| i.to_string()).take(50).collect();
        if csv.is_empty() { continue; }
        let url = format!("{GB}/{}/Multi?_csvRowIds={}&_csvProperties=_idRow,_sName,_aFiles,_sText,_aRequirements,_aSubmitter,_aGame", kind.api(), csv.join(","));
        // the same library is there for several games, under one namespace
        if let Some(json) = get(http, &url).await { out.extend(parse_pages(kind, &json).into_iter().filter(|p| p.game == game)); }
    }
    // in the order they were asked for
    out.sort_by_key(|p| ids.iter().position(|x| *x == (p.kind, p.id)));
    out
}

async fn search(http: &reqwest::Client, ns: &str, game: u64) -> Vec<(Kind, u64)> {
    let mut out = Vec::new();
    for kind in [Kind::Tool, Kind::Mod] {
        let Ok(url) = reqwest::Url::parse_with_params(&format!("{GB}/Util/Search/Results"), [("_sModelName", kind.api()), ("_sOrder", "best_match"), ("_idGameRow", &game.to_string()), ("_nPage", "1"), ("_sSearchString", last(ns))]) else { continue };
        let Some(json) = get(http, url.as_str()).await else { continue };
        let v: Value = serde_json::from_str(&json).unwrap_or_default();
        out.extend(v["_aRecords"].as_array().into_iter().flatten().filter_map(|r| num(&r["_idRow"])).take(15).map(|i| (kind, i)));
    }
    out
}

/// A namespace as `InstallMeta::library` keeps it.
pub fn key(ns: &str) -> String { ini::norm_ns(ns) }

/// What players call it.
pub fn name(ns: &str) -> String { ini::library_name(ns) }

/// Which mod needs a library, and which one.
pub struct Wanted<'a> { pub game: &'a str, pub ns: &'a str, pub needed_by: &'a str, pub source: Option<&'a ModSource>, pub pressed: bool }

/// The download that brings a missing library, or None when no file on GameBanana that could be found is it. `pressed`: the player asked for
/// it, so the search is made again too.
pub async fn find(http: &reqwest::Client, data: &Path, w: &Wanted<'_>) -> Option<QueueRequest> {
    let game = crate::games::def(w.game)?.gamebanana_id as u64;
    let key = key(w.ns);
    let mut seen: HashSet<(Kind, u64)> = HashSet::new();
    let mut left = MAX_OPENED;
    let but = w.source.and_then(|s| s.file_id);
    let mut ask: Vec<(Kind, u64)> = w.source.filter(|s| s.mod_id > 0).map(|s| (Kind::Mod, s.mod_id)).into_iter().collect();
    for step in 0..4 {
        let next: Vec<(Kind, u64)> = match step {
            0 | 2 => std::mem::take(&mut ask),
            1 => PAGES.iter().filter(|(n, g, _)| *g == w.game && *n == plain(last(w.ns))).map(|(.., id)| (Kind::Mod, *id)).collect(),
            _ => {
                let tried = (w.game.to_string(), key.clone());
                if !w.pressed && lk(&NOT_FOUND).get(&tried).is_some_and(|t| t.elapsed() < SEARCH_AGAIN) { return None; }
                left = MAX_OPENED;
                search(http, w.ns, game).await
            }
        }.into_iter().filter(|p| seen.insert(*p)).collect();
        if next.is_empty() { continue; }
        let found = pages(http, &next, game).await;
        if step == 0 { ask = found.iter().flat_map(|p| links(&p.text)).take(12).collect(); }
        for (page, f) in to_open(&found, w.ns, but) {
            if left == 0 { break; }
            if !lk(&OPENED).contains_key(&f.id) { left -= 1; }
            match open(http, data, f).await {
                Ok(d) if d.contains(&key) => {
                    let req = request(w, page, f);
                    if crate::blocked::refuse(&req).is_ok() { return Some(req); }
                }
                Ok(_) => {}
                Err(e) => crate::logs::warn(format!("couldn't look into {} for {}: {e}", f.name, w.ns)),
            }
        }
    }
    lk(&NOT_FOUND).insert((w.game.to_string(), key), Instant::now());
    None
}

fn request(w: &Wanted<'_>, page: &Page, f: &File) -> QueueRequest {
    let link = format!("https://gamebanana.com/{}/{}", page.kind.path(), page.id);
    // on a page of its own it keeps the page, for updates. Beside somebody's mod it isn't that mod
    let own = page.kind == Kind::Mod && own_page(&page.name, w.ns);
    let source = own.then(|| ModSource { site: "gamebanana".into(), mod_id: page.id, file_id: Some(f.id), url: link.clone(), submitter: page.by.clone(), file_name: Some(f.name.clone()), remote_updated: (f.added > 0).then_some(f.added) });
    QueueRequest {
        game: w.game.into(), gb_mod_id: if own { page.id } else { 0 }, file_id: f.id, url: format!("https://gamebanana.com/dl/{}", f.id), file_name: f.name.clone(), size: f.size, md5: f.md5.clone(),
        meta: InstallMeta {
            name: Some(if own { page.name.clone() } else { ini::library_name(w.ns) }), library: Some(ini::norm_ns(w.ns)), needed_by: Some(w.needed_by.into()),
            notes: (!own).then_some(link), source, ..Default::default()
        },
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(kind: Kind, id: u64, name: &str, files: &[(u64, &str, u64, i64, bool)]) -> Page {
        Page { kind, id, game: 1, name: name.into(), by: None, text: String::new(), files: files.iter().map(|&(id, n, size, added, archived)| File { id, name: n.into(), size, added, archived, md5: None }).collect() }
    }

    #[test]
    fn a_page_says_where_its_libraries_are() {
        let html = r#"Required : KatMatcapFX , RabbitFX And <a href="https://gamebanana.com/tools/25547">KatJiggerPhysic</a> or https://gamebanana.com/mods/12?x=1, https://gamebanana.com/members/4, https://gamebanana.com/mods/12"#;
        assert_eq!(links(html), [(Kind::Tool, 25547), (Kind::Mod, 12)]);
        let json = r#"[{"_idRow":5,"_sName":"A","_aGame":{"_idRow":19567},"_sText":"x","_aRequirements":[["Lib","https:\/\/gamebanana.com\/mods\/77"]],"_aFiles":[{"_idRow":9,"_sFile":"a.zip","_nFilesize":8,"_tsDateAdded":3}]}]"#;
        let p = parse_pages(Kind::Mod, json);
        assert_eq!((p[0].game, p[0].files[0].id, links(&p[0].text)), (19567, 9, vec![(Kind::Mod, 77)]));
        assert!(parse_pages(Kind::Mod, r#"{"_sErrorCode":"X"}"#).is_empty());
    }

    #[test]
    fn small_archives_are_opened_first_by_name_then_by_age_and_never_the_mod_itself() {
        let pages = [page(Kind::Mod, 1, "Coat", &[(1, "coat.zip", 900, 9, false), (2, "readme.txt", 5, 9, false), (3, "extra.7z", 50, 8, false), (4, "Glow_FX_v2.zip", 50, 2, false), (5, "glowfx_old.zip", 50, 7, true), (6, "huge.rar", MAX_SIZE + 1, 9, false)])];
        assert_eq!(to_open(&pages, "global\\GlowFX", Some(1)).iter().map(|(_, f)| f.id).collect::<Vec<_>>(), [4, 3, 5]);
    }

    #[test]
    fn only_a_file_that_is_nothing_but_the_library_counts() {
        let t = tempfile::tempdir().unwrap();
        let put = |d: &str, f: &str, text: &str| { let p = t.path().join(d); std::fs::create_dir_all(&p).unwrap(); std::fs::write(p.join(f), text).unwrap(); p };
        const LIB: &str = "namespace = GlowFX\n[CommandListSetParams]\nx = 1\n[ShaderRegexGlow]\nshader_model = ps_5_0\n";
        assert_eq!(declares(&put("lib", "Whatever.ini", LIB)), ["glowfx"]);
        // called like it, but it says nothing
        assert!(declares(&put("name", "GlowFX.ini", "[CommandListSetParams]\nx = 1\n")).is_empty());
        // a skin that brings its own copy
        put("skin", "GlowFX.ini", LIB);
        assert!(declares(&put("skin", "coat.ini", "[TextureOverrideBody]\nhash = 11112222\nib = ResourceBody\ndrawindexed = auto\n")).is_empty());
        put("program", "setup.exe", "MZ");
        assert!(declares(&put("program", "GlowFX.ini", LIB)).is_empty());
    }

    #[test]
    fn a_library_beside_a_mod_is_not_that_mod() {
        let src = ModSource { site: "gamebanana".into(), mod_id: 1, ..Default::default() };
        let w = Wanted { game: "zzz", ns: "GlowFX", needed_by: "Coat", source: Some(&src), pressed: false };
        let f = [(4, "g.zip", 50, 2, false)];
        let beside = page(Kind::Mod, 1, "Coat", &f);
        let r = request(&w, &beside, &beside.files[0]);
        assert_eq!((r.meta.name.as_deref(), r.meta.source.is_none(), r.gb_mod_id, r.meta.notes.as_deref()), (Some("GlowFX"), true, 0, Some("https://gamebanana.com/mods/1")));
        let own = page(Kind::Mod, 2, "ZZMI Glow FX", &f);
        let r = request(&w, &own, &own.files[0]);
        assert_eq!((r.meta.name.as_deref(), r.meta.source.map(|s| s.mod_id), r.gb_mod_id), (Some("ZZMI Glow FX"), Some(2), 2));
        // a tool's number is no mod's
        let tool = page(Kind::Tool, 3, "GlowFX", &f);
        let r = request(&w, &tool, &tool.files[0]);
        assert_eq!((r.gb_mod_id, r.meta.source.is_none(), r.meta.notes.as_deref()), (0, true, Some("https://gamebanana.com/tools/3")));
    }

    /// What a copy of a real library is told to be: `GACHAMOD_COPY=<folder with gachamod.sqlite, whose games point into a copy>`.
    #[test]
    #[ignore]
    fn a_real_library() {
        let dir = std::path::PathBuf::from(std::env::var("GACHAMOD_COPY").unwrap());
        let db = crate::db::Db::open(&dir.join("gachamod.sqlite")).unwrap().shared();
        for game in ["zzz", "ww", "gi"] {
            let was: HashMap<String, crate::model::ModEntry> = crate::library::list(&db.lock().unwrap(), game).unwrap().into_iter().map(|m| (m.id.clone(), m)).collect();
            let at = Instant::now();
            let all = crate::library::scan(&db, game).unwrap();
            println!("{game}: {} mods in {:.2} s", all.len(), at.elapsed().as_secs_f32());
            for m in &all {
                let old = was.get(&m.id);
                if m.library.is_some() || old.is_none_or(|o| o.name != m.name || o.character != m.character || o.enabled != m.enabled) {
                    println!("  {} | {:?} | library {:?} | on {} | was {:?}", m.name, m.character, m.library, m.enabled, old.map(|o| (&o.name, &o.character, o.enabled)));
                }
                let missing = ini::missing_libraries_shared(&db, game, &m.id).unwrap();
                if !missing.is_empty() { println!("  {} lacks {missing:?}", m.name); }
            }
        }
    }

    /// Asks GameBanana: `cargo test -p gacha-core real_pages -- --ignored --nocapture`.
    #[tokio::test]
    #[ignore]
    async fn real_pages() {
        let t = tempfile::tempdir().unwrap();
        let http = reqwest::Client::builder().user_agent("Mozilla/5.0").build().unwrap();
        let src = |mod_id, file_id| ModSource { site: "gamebanana".into(), mod_id, file_id: Some(file_id), ..Default::default() };
        let (phoenix, robin) = (src(732787, 1946232), src(757791, 1));
        for (ns, source) in [("KatMatcapFX", &phoenix), ("KatJiggerPhysic", &phoenix), ("RabbitFX", &phoenix), ("KatMatcapFX", &robin), ("KatJiggerPhysic", &robin), ("NobodyHasThisFX", &phoenix)] {
            let at = Instant::now();
            let r = find(&http, t.path(), &Wanted { game: "zzz", ns, needed_by: "A mod", source: Some(source), pressed: true }).await;
            println!("{ns} for {}: {:?} in {:.1} s", source.mod_id, r.map(|r| (r.file_id, r.file_name, r.meta.name, r.meta.notes, r.meta.source.map(|s| s.mod_id))), at.elapsed().as_secs_f32());
        }
    }
}
