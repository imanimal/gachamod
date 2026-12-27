//! Mods on other sites whose files download without a visit: releases on GitHub, GitLab and Codeberg, files on Hugging Face, Dropbox
//! and Google Drive links that give the file itself, and any https link that ends in an archive's name. `files` says what a
//! link leads to, and the queue takes one of those like a file of GameBanana's (`QueueRequest` with a link and no file id).
//! Only https, only names the internet knows (never this PC or its network), and a redirect stays with the site it came from.

use crate::download::site_of;
use crate::error::{Error, Result};
use crate::pack::percent_decode;
use crate::queue::QueueRequest;
use reqwest::Url;
use serde::Serialize;
use serde_json::Value;
use std::net::IpAddr;
use std::time::Duration;

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct DirectFiles { pub site: String, pub page: String, pub files: Vec<DirectFile> }

/// `size` in bytes and `added` in unix seconds, None where the site doesn't say.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct DirectFile { pub name: String, pub url: String, pub size: Option<u64>, pub added: Option<i64> }

/// Sites that show a page, a wait or a sign-in before the file, also behind a link with an archive's name.
const VISIT: &[&str] = &["patreon.com", "mega.nz", "mega.io", "nexusmods.com", "ko-fi.com", "mediafire.com", "gumroad.com", "boosty.to", "gamebanana.com"];

/// Where each site sends its files from, besides itself.
const FILES_FROM: &[(&str, &[&str])] = &[
    ("github.com", &["githubusercontent.com"]),
    ("huggingface.co", &["hf.co"]),
    ("dropbox.com", &["dropboxusercontent.com"]),
    ("gitlab.com", &["gitlab-static.net"]),
];

fn on(host: &str, domain: &str) -> bool { host == domain || host.strip_suffix(domain).is_some_and(|h| h.ends_with('.')) }

/// The name a site is registered under: "example.com" of "dl.example.com", "example.co.uk" of "www.example.co.uk".
fn registered(host: &str) -> String {
    let l: Vec<&str> = host.split('.').collect();
    let n = if l.len() > 2 && l[l.len() - 1].len() == 2 && l[l.len() - 2].len() <= 3 { 3 } else { 2 };
    l[l.len().saturating_sub(n)..].join(".")
}

/// A link gachamod may ask by itself: https, a name on the internet, nobody's password in it, the usual port.
pub fn check(link: &str) -> Result<Url> {
    let no = |why: &str| Error::Invalid(format!("gachamod can't download from that link: {why}"));
    let u = Url::parse(link.trim()).map_err(|_| no("it isn't a whole web address"))?;
    if u.scheme() != "https" { return Err(no("only links that start with https:// work")); }
    let host = u.host_str().unwrap_or_default().trim_end_matches('.').to_ascii_lowercase();
    let named = matches!(u.host(), Some(url::Host::Domain(_))) && host.contains('.') && !host.split('.').next_back().is_some_and(|t| t.chars().all(|c| c.is_ascii_digit()));
    let inside = ["localhost", "local", "internal", "lan", "home", "intranet", "corp", "test", "arpa", "onion", "invalid"].iter().any(|t| on(&host, t));
    if !named || inside { return Err(no("it leads to this PC or a private network")); }
    if !u.username().is_empty() || u.password().is_some() || u.port().is_some_and(|p| p != 443) { return Err(no("it has a sign-in or a port in it")); }
    Ok(u)
}

/// A request for the queue that isn't about files of GameBanana's or this PC's: every link in it follows the rules.
pub fn allow(req: &QueueRequest) -> Result<()> {
    if req.local_path.is_some() { return Ok(()); }
    let own = (req.file_id == 0).then_some(&req.url);
    let more = req.alternates.iter().chain(&req.then).chain(&req.main).filter(|f| f.file_id == 0).map(|f| &f.url);
    own.into_iter().chain(more).try_for_each(|l| check(l).map(|_| ()))
}

/// A number for a link, for the name of its download on this PC.
pub fn short_id(link: &str) -> String {
    use md5::{Digest, Md5};
    hex::encode(&Md5::digest(link)[..4])
}

/// A redirect from `first` may go to `next`: the same site, or where that site keeps its files.
fn belongs(first: &Url, next: &Url) -> bool {
    let (Some(a), Some(b)) = (first.host_str(), next.host_str()) else { return false };
    if check(next.as_str()).is_err() { return false; }
    // Google's sites are many, and only the ones with files are Drive's
    if on(a, "google.com") { return on(b, "drive.google.com") || on(b, "drive.usercontent.google.com") || on(b, "googleusercontent.com"); }
    on(b, &registered(a)) || FILES_FROM.iter().any(|(s, from)| on(a, s) && from.iter().any(|f| on(b, f)))
}

/// An address on this PC or its network.
fn local(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let o = v.octets();
            v.is_loopback() || v.is_private() || v.is_link_local() || v.is_unspecified() || v.is_broadcast() || v.is_multicast() || v.is_documentation()
                || o[0] == 0 || (o[0] == 100 && (64..128).contains(&o[1])) || (o[0] == 192 && o[1] == 0 && o[2] == 0) || (o[0] == 198 && (18..20).contains(&o[1])) || o[0] >= 240
        }
        IpAddr::V6(v) => match v.to_ipv4_mapped() {
            Some(v4) => local(v4.into()),
            None => v.is_loopback() || v.is_unspecified() || v.is_multicast() || (v.segments()[0] & 0xfe00) == 0xfc00 || (v.segments()[0] & 0xffc0) == 0xfe80,
        },
    }
}

/// Names lead to addresses on the internet only, whatever a name server says.
struct Outside;
impl reqwest::dns::Resolve for Outside {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        Box::pin(async move {
            let found: Vec<_> = tokio::net::lookup_host((name.as_str(), 0)).await?.filter(|a| !local(a.ip())).collect();
            if found.is_empty() { return Err("the name leads to no address on the internet".into()); }
            Ok(Box::new(found.into_iter()) as reqwest::dns::Addrs)
        })
    }
}

/// The client for these links: `http_client`, kept to the rules at the top.
pub fn client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .user_agent(crate::user_agent())
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(30))
        .https_only(true)
        .dns_resolver(std::sync::Arc::new(Outside))
        .redirect(reqwest::redirect::Policy::custom(|a| {
            let ok = a.previous().len() < 10 && a.previous().first().is_some_and(|first| belongs(first, a.url()));
            if ok { a.follow() } else { a.error("the link leads to another site") }
        }))
        .build()?)
}

fn archive(name: &str) -> bool { matches!(name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).as_deref(), Some("zip" | "7z" | "rar")) }

/// The last part of a link's path as a name: "Coat%20v2.zip" is "Coat v2.zip".
fn last_name(u: &Url) -> String { percent_decode(u.path_segments().and_then(|mut s| s.next_back()).unwrap_or_default()) }

/// Where the sites answer. Tests put a server of their own there.
struct Api { github: String, gitlab: String, codeberg: String, hugging: String }
impl Default for Api {
    fn default() -> Self {
        Api { github: "https://api.github.com".into(), gitlab: "https://gitlab.com/api/v4".into(), codeberg: "https://codeberg.org/api/v1".into(), hugging: "https://huggingface.co/api".into() }
    }
}

/// The archives a link leads to. None in the list: the site needs a visit, or there is nothing to install there.
pub async fn files(http: &reqwest::Client, link: &str) -> Result<DirectFiles> { files_at(http, link, &Api::default()).await }

async fn files_at(http: &reqwest::Client, link: &str, api: &Api) -> Result<DirectFiles> {
    let u = check(link)?;
    let host = u.host_str().unwrap_or_default().to_ascii_lowercase();
    let site = site_of(u.as_str());
    let none = || DirectFiles { site: site.clone(), page: u.to_string(), files: Vec::new() };
    if VISIT.iter().any(|v| on(&host, v)) { return Ok(none()); }
    let host = host.trim_start_matches("www.").to_string();
    let path: Vec<String> = u.path_segments().into_iter().flatten().filter(|s| !s.is_empty()).map(percent_decode).collect();
    let at = |i: usize| path.get(i).map(String::as_str).unwrap_or_default();
    let done = |page: String, files: Vec<DirectFile>| Ok(DirectFiles { site: site.clone(), page, files });
    match host.as_str() {
        "github.com" | "codeberg.org" if path.len() >= 2 => {
            let page = format!("https://{host}/{}/{}", at(0), at(1));
            // a page that shows one file of the repository: the file itself
            if at(2) == "blob" && archive(&last_name(&u)) { return one(http, &u.as_str().replacen("/blob/", "/raw/", 1), page).await; }
            if at(2) == "src" && archive(&last_name(&u)) { return one(http, &u.as_str().replacen("/src/", "/raw/", 1), page).await; }
            if at(2) == "releases" && at(3) == "download" && path.len() > 5 { return one(http, u.as_str(), format!("{page}/releases/tag/{}", part(at(4)))).await; }
            if archive(&last_name(&u)) { return one(http, u.as_str(), page).await; }
            let which = if at(2) == "releases" && at(3) == "tag" && path.len() > 4 { format!("tags/{}", part(&path[4..].join("/"))) }
                else if path.len() == 2 || at(2) == "releases" { "latest".into() } else { return Ok(none()) };
            let base = if host == "github.com" { format!("{}/repos", api.github) } else { format!("{}/repos", api.codeberg) };
            let repo = format!("{base}/{}/{}/releases", part(at(0)), part(at(1).trim_end_matches(".git")));
            let release = match ask(http, &site, &format!("{repo}/{which}")).await? {
                Some(r) => Some(r),
                // only releases marked as not final yet: the newest of those
                None if which == "latest" => ask(http, &site, &format!("{repo}?per_page=5&limit=5")).await?.and_then(|l| l.as_array()?.iter().find(|r| r["draft"] != true).cloned()),
                None => None,
            };
            let Some(r) = release else { return done(format!("{page}/releases"), Vec::new()) };
            let files = r["assets"].as_array().into_iter().flatten().filter_map(|a| file(&a["name"], &a["browser_download_url"], a["size"].as_u64(), a["updated_at"].as_str().or(a["created_at"].as_str()).or(r["published_at"].as_str()))).collect();
            done(r["html_url"].as_str().filter(|h| check(h).is_ok()).map_or_else(|| format!("{page}/releases"), str::to_string), files)
        }
        "gitlab.com" if path.len() >= 2 => {
            let cut = path.iter().position(|p| p == "-").unwrap_or(path.len());
            let (project, rest) = (path[..cut].join("/"), path.get(cut + 1..).unwrap_or_default());
            let page = format!("https://gitlab.com/{project}");
            if archive(&last_name(&u)) { return one(http, &u.as_str().replacen("/-/blob/", "/-/raw/", 1), page).await; }
            let tag = match rest { [] => None, [r] if r == "releases" => None, [r, tag @ ..] if r == "releases" => Some(tag.join("/")).filter(|t| t != "permalink/latest"), _ => return Ok(none()) };
            let list = format!("{}/projects/{}/releases", api.gitlab, part(&project));
            let r = match &tag {
                Some(t) => ask(http, &site, &format!("{list}/{}", part(t))).await?,
                None => ask(http, &site, &format!("{list}?per_page=1")).await?.and_then(|l| l.as_array()?.first().cloned()),
            };
            let Some(r) = r else { return done(format!("{page}/-/releases"), Vec::new()) };
            // a release can link to other sites: only what GitLab has itself
            let files = r["assets"]["links"].as_array().into_iter().flatten().filter_map(|a| {
                let own = [&a["direct_asset_url"], &a["url"]].into_iter().find(|l| l.as_str().and_then(|l| Url::parse(l).ok()).is_some_and(|l| l.host_str() == Some("gitlab.com")))?;
                let name = if a["name"].as_str().is_some_and(archive) { a["name"].clone() } else { last_name(&Url::parse(own.as_str()?).ok()?).into() };
                file(&name, own, None, r["released_at"].as_str())
            }).collect();
            done(format!("{page}/-/releases/{}", r["tag_name"].as_str().map(part).unwrap_or_default()), files)
        }
        "huggingface.co" | "hf.co" if path.len() >= 2 => {
            let (kind, own) = match at(0) { "datasets" | "spaces" => (at(0), 1), _ => ("models", 0) };
            if path.len() < own + 2 { return Ok(none()); }
            let repo = path[..own + 2].join("/");
            let (page, rest) = (format!("https://huggingface.co/{repo}"), &path[own + 2..]);
            if matches!(rest.first().map(String::as_str), Some("blob" | "resolve")) && archive(&last_name(&u)) {
                return one(http, &format!("{page}/resolve/{}", rest[1..].iter().map(|p| part(p)).collect::<Vec<_>>().join("/")), page.clone()).await;
            }
            let (branch, dir) = match rest { [] => ("main".to_string(), String::new()), [t, b, dir @ ..] if t == "tree" => (b.clone(), dir.join("/")), _ => return Ok(none()) };
            let list = ask(http, &site, &format!("{}/{kind}/{}/{}/tree/{}?recursive=true", api.hugging, part(at(own)), part(at(own + 1)), part(&branch))).await?;
            let files = list.as_ref().and_then(Value::as_array).into_iter().flatten().filter_map(|f| {
                let p = f["path"].as_str().filter(|p| f["type"] == "file" && (dir.is_empty() || p.strip_prefix(&dir).is_some_and(|r| r.starts_with('/'))))?;
                let link = format!("{page}/resolve/{}/{}", part(&branch), p.split('/').map(part).collect::<Vec<_>>().join("/"));
                file(&p.rsplit('/').next()?.into(), &link.into(), f["size"].as_u64(), None)
            }).collect();
            done(page, files)
        }
        "dropbox.com" => {
            // "dl=1" gives the file where "dl=0" shows a page about it
            if !archive(&last_name(&u)) { return Ok(none()); }
            let mut to = u.clone();
            let keep: Vec<(String, String)> = u.query_pairs().filter(|(k, _)| k != "dl").map(|(k, v)| (k.into_owned(), v.into_owned())).collect();
            to.query_pairs_mut().clear().extend_pairs(keep).append_pair("dl", "1");
            one(http, to.as_str(), u.to_string()).await
        }
        "drive.google.com" => {
            let id = if at(0) == "file" && at(1) == "d" { at(2).to_string() } else { u.query_pairs().find(|(k, _)| k == "id").map(|(_, v)| v.into_owned()).unwrap_or_default() };
            if id.is_empty() || at(0) == "drive" { return Ok(none()); }
            // a large file gets a page with a question instead, and that one needs the browser
            one(http, &format!("https://drive.google.com/uc?export=download&id={}", part(&id)), u.to_string()).await
        }
        _ if archive(&last_name(&u)) => one(http, u.as_str(), u.to_string()).await,
        _ => Ok(none()),
    }
}

/// One part of a path, with what isn't plain in it escaped, slashes too.
fn part(s: &str) -> String {
    let mut u = Url::parse("https://x/").expect("a link");
    if let Ok(mut p) = u.path_segments_mut() { p.pop_if_empty().push(s); }
    u.path().trim_start_matches('/').into()
}

/// An archive in a site's list, when its link is one gachamod may ask.
fn file(name: &Value, link: &Value, size: Option<u64>, when: Option<&str>) -> Option<DirectFile> {
    let (name, url) = (name.as_str()?, link.as_str()?);
    if !archive(name) || check(url).is_err() { return None; }
    Some(DirectFile { name: name.into(), url: url.into(), size, added: when.and_then(|t| Some(chrono::DateTime::parse_from_rfc3339(t).ok()?.timestamp())) })
}

/// What a site's own list says, or None when it knows no such thing.
async fn ask(http: &reqwest::Client, site: &str, url: &str) -> Result<Option<Value>> {
    let r = http.get(url).header("Accept", "application/json").timeout(Duration::from_secs(20)).send().await.map_err(|e| Error::unreachable(site, e.without_url()))?;
    match r.status().as_u16() {
        404 | 410 => Ok(None),
        429 => Err(Error::RateLimited { site: site.into(), wait: "a few minutes" }),
        403 if r.headers().get("x-ratelimit-remaining").is_some_and(|v| v == "0") => Err(Error::RateLimited { site: site.into(), wait: "an hour" }),
        200..=299 => Ok(Some(r.json().await?)),
        status => Err(Error::Site { site: site.into(), status, message: "The list of files didn't come. Try again in a few minutes".into() }),
    }
}

/// A link to one file: the list with it when it really gives a file, with its size and name as the site says them, else an empty one.
async fn one(http: &reqwest::Client, link: &str, page: String) -> Result<DirectFiles> {
    let u = check(link)?;
    let site = site_of(link);
    Ok(DirectFiles { files: look(http, &u, &site).await?.into_iter().collect(), site, page })
}

async fn look(http: &reqwest::Client, u: &Url, site: &str) -> Result<Option<DirectFile>> {
    // the first byte only: some sites don't answer a HEAD, and this says the whole size too
    let r = http.get(u.clone()).header("Range", "bytes=0-0").timeout(Duration::from_secs(20)).send().await;
    let r = match r { Ok(r) => r, Err(e) if e.is_redirect() => return Ok(None), Err(e) => return Err(Error::unreachable(site, e.without_url())) };
    if r.status().as_u16() == 429 { return Err(Error::RateLimited { site: site.into(), wait: "a few minutes" }); }
    let head = |k: &str| r.headers().get(k).and_then(|v| v.to_str().ok()).map(str::to_string);
    if !r.status().is_success() || head("content-type").is_some_and(|t| t.starts_with("text/html")) { return Ok(None); }
    let size = head("content-range").and_then(|c| c.rsplit('/').next()?.trim().parse().ok()).or_else(|| (r.status().as_u16() == 200).then(|| r.content_length()).flatten()).filter(|n| *n > 0);
    let name = head("content-disposition").and_then(|d| said_name(&d)).filter(|n| archive(n)).or_else(|| Some(last_name(u)).filter(|n| archive(n)));
    Ok(name.map(|name| DirectFile { name, url: u.to_string(), size, added: head("last-modified").and_then(|d| Some(chrono::DateTime::parse_from_rfc2822(&d).ok()?.timestamp())) }))
}

/// The file's name in a Content-Disposition header.
fn said_name(d: &str) -> Option<String> {
    let find = |k: &str| d.split(';').find_map(|p| p.trim().strip_prefix(k).map(|v| v.trim_matches('"').to_string()));
    find("filename*=UTF-8''").map(|n| percent_decode(&n)).or_else(|| find("filename="))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::io::{BufRead, BufReader, Write};
    use std::sync::{Arc, Mutex};

    /// A server that answers these paths (with their query) with (status and headers, body), and what it was asked.
    fn site(pages: &[(&str, &str, &str)]) -> (String, Arc<Mutex<Vec<String>>>) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap();
        let pages: HashMap<String, (String, String)> = pages.iter().map(|(p, h, b)| (p.to_string(), (h.to_string(), b.to_string()))).collect();
        let asked: Arc<Mutex<Vec<String>>> = Arc::default();
        let log = asked.clone();
        std::thread::spawn(move || for mut s in l.incoming().flatten() {
            let head: Vec<String> = BufReader::new(s.try_clone().unwrap()).lines().map_while(std::result::Result::ok).take_while(|l| !l.is_empty()).collect();
            let path = head.first().and_then(|l| l.split(' ').nth(1)).unwrap_or_default().to_string();
            log.lock().unwrap().push(path.clone());
            let (h, b) = pages.get(&path).cloned().unwrap_or(("404 Not Found".into(), "{}".into()));
            let _ = write!(s, "HTTP/1.1 {h}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}", b.len());
        });
        (format!("http://{at}"), asked)
    }
    fn plain() -> reqwest::Client { reqwest::Client::builder().no_proxy().build().unwrap() }
    fn api(at: &str) -> Api { Api { github: format!("{at}/gh"), gitlab: format!("{at}/gl"), codeberg: format!("{at}/cb"), hugging: format!("{at}/hf") } }
    const JSON: &str = "200 OK\r\nContent-Type: application/json";

    #[tokio::test]
    async fn a_github_link_leads_to_its_releases_archives() {
        let asset = |n: &str, size: u32| format!(r#"{{"name":"{n}","size":{size},"updated_at":"2026-11-02T10:00:00Z","browser_download_url":"https://github.com/ren/coat/releases/download/v2/{n}"}}"#);
        let newest = format!(r#"{{"html_url":"https://github.com/ren/coat/releases/tag/v2","tag_name":"v2","assets":[{},{},{}]}}"#, asset("Coat.v2.zip", 5000), asset("notes.txt", 5), asset("Coat.v2.7z", 4000));
        let (at, asked) = site(&[
            ("/gh/repos/ren/coat/releases/latest", JSON, &newest),
            ("/gh/repos/ren/coat/releases/tags/v2", JSON, &newest),
            ("/gh/repos/ren/early/releases?per_page=5&limit=5", JSON, &format!("[{},{}]", r#"{"draft":true,"assets":[]}"#, newest)),
            ("/gh/repos/ren/busy/releases/latest", "403 Forbidden\r\nx-ratelimit-remaining: 0", "{}"),
        ]);
        let want = [
            DirectFile { name: "Coat.v2.zip".into(), url: "https://github.com/ren/coat/releases/download/v2/Coat.v2.zip".into(), size: Some(5000), added: Some(1_793_613_600) },
            DirectFile { name: "Coat.v2.7z".into(), url: "https://github.com/ren/coat/releases/download/v2/Coat.v2.7z".into(), size: Some(4000), added: Some(1_793_613_600) },
        ];
        for link in ["https://github.com/ren/coat", "https://www.github.com/ren/coat.git", "https://github.com/ren/coat/releases", "https://github.com/ren/coat/releases/latest", "https://github.com/ren/coat/releases/tag/v2", "https://github.com/ren/early"] {
            let f = files_at(&plain(), link, &api(&at)).await.unwrap();
            assert_eq!((f.site.as_str(), f.page.as_str()), ("GitHub", "https://github.com/ren/coat/releases/tag/v2"), "{link}");
            assert_eq!(f.files, want, "{link}");
        }
        assert!(asked.lock().unwrap().iter().all(|p| p.starts_with("/gh/")));
        // other pages of it, and one without a release, have nothing to take
        for link in ["https://github.com/ren/coat/issues/3", "https://github.com/ren", "https://github.com/ren/none"] { assert!(files_at(&plain(), link, &api(&at)).await.unwrap().files.is_empty(), "{link}"); }
        assert!(matches!(files_at(&plain(), "https://github.com/ren/busy", &api(&at)).await, Err(Error::RateLimited { wait: "an hour", .. })));
    }

    #[tokio::test]
    async fn gitlab_codeberg_and_hugging_face_say_what_they_have() {
        let (at, _) = site(&[
            ("/gl/projects/ren%2Fmods%2Fcoat/releases?per_page=1", JSON, r#"[{"tag_name":"v 2","released_at":"2026-11-02T10:00:00.000Z","assets":{"links":[
                {"name":"The coat","url":"https://gitlab.com/ren/mods/coat/-/package_files/9/download","direct_asset_url":"https://gitlab.com/ren/mods/coat/-/releases/v2/downloads/Coat.zip"},
                {"name":"Elsewhere.zip","url":"https://mega.nz/file/x","direct_asset_url":"https://mega.nz/file/x"}]}}]"#),
            ("/cb/repos/ren/coat/releases/tags/v1%2Fbeta", JSON, r#"{"html_url":"https://codeberg.org/ren/coat/releases/tag/v1/beta","assets":[{"name":"Coat.rar","size":7,"created_at":"2026-11-02T10:00:00Z","browser_download_url":"https://codeberg.org/ren/coat/releases/download/v1/Coat.rar"}]}"#),
            ("/hf/models/ren/coat/tree/main?recursive=true", JSON, r#"[{"type":"directory","path":"zzz"},{"type":"file","path":"zzz/My coat.zip","size":12},{"type":"file","path":"gi/Other.zip","size":13},{"type":"file","path":"README.md","size":1}]"#),
        ]);
        let f = files_at(&plain(), "https://gitlab.com/ren/mods/coat/-/releases", &api(&at)).await.unwrap();
        assert_eq!((f.site.as_str(), f.page.as_str(), f.files.len()), ("GitLab", "https://gitlab.com/ren/mods/coat/-/releases/v%202", 1), "{f:?}");
        assert_eq!((f.files[0].name.as_str(), f.files[0].url.as_str()), ("Coat.zip", "https://gitlab.com/ren/mods/coat/-/releases/v2/downloads/Coat.zip"));
        let f = files_at(&plain(), "https://codeberg.org/ren/coat/releases/tag/v1/beta", &api(&at)).await.unwrap();
        assert_eq!((f.site.as_str(), f.files[0].name.as_str(), f.files[0].size), ("Codeberg", "Coat.rar", Some(7)));
        let all = files_at(&plain(), "https://huggingface.co/ren/coat", &api(&at)).await.unwrap();
        assert_eq!((all.site.as_str(), all.files.len()), ("Hugging Face", 2));
        let f = files_at(&plain(), "https://huggingface.co/ren/coat/tree/main/zzz", &api(&at)).await.unwrap();
        assert_eq!(f.files, [DirectFile { name: "My coat.zip".into(), url: "https://huggingface.co/ren/coat/resolve/main/zzz/My%20coat.zip".into(), size: Some(12), added: None }]);
    }

    /// A link to one file is only offered when it gives the file, not a page about it.
    #[tokio::test]
    async fn a_link_to_a_file_is_looked_at_first() {
        let (at, _) = site(&[
            ("/a/Coat%20v2.zip", "206 Partial Content\r\nContent-Type: application/zip\r\nContent-Range: bytes 0-0/123456\r\nLast-Modified: Mon, 02 Nov 2026 10:00:00 GMT", "x"),
            ("/page.zip", "200 OK\r\nContent-Type: text/html; charset=utf-8", "<html>"),
            ("/get?id=1", "200 OK\r\nContent-Type: application/octet-stream\r\nContent-Disposition: attachment; filename=\"x.7z\"; filename*=UTF-8''Coat%20%E5%A4%B4.7z", "xyz"),
            ("/program", "200 OK\r\nContent-Type: application/octet-stream\r\nContent-Disposition: attachment; filename=\"x.exe\"", "xyz"),
        ]);
        let get = |p: &str| { let u = Url::parse(&format!("{at}{p}")).unwrap(); async move { look(&plain(), &u, "the site").await.unwrap() } };
        let f = get("/a/Coat%20v2.zip").await.unwrap();
        assert_eq!((f.name.as_str(), f.size, f.added), ("Coat v2.zip", Some(123_456), Some(1_793_613_600)));
        let f = get("/get?id=1").await.unwrap();
        assert_eq!((f.name.as_str(), f.size), ("Coat 头.7z", Some(3)));
        for p in ["/page.zip", "/program", "/gone.zip"] { assert_eq!(get(p).await, None, "{p}"); }
    }

    #[tokio::test]
    async fn sites_that_need_a_visit_have_no_files() {
        for link in ["https://www.patreon.com/posts/1", "https://mega.nz/file/a.zip", "https://www.nexusmods.com/x/mods/1", "https://ko-fi.com/s/1", "https://example.com/mods", "https://drive.google.com/drive/folders/1", "https://www.dropbox.com/scl/fo/x/y?dl=0"] {
            let f = files(&client().unwrap(), link).await.unwrap();
            assert!(f.files.is_empty() && f.page.starts_with("https://") && !f.site.is_empty(), "{f:?}");
        }
    }

    /// Asks the real sites: DIRECT_LINKS="https://github.com/a/b https://..." prints what each leads to.
    #[tokio::test]
    #[ignore = "needs links: DIRECT_LINKS"]
    async fn real_links() {
        let http = client().unwrap();
        for link in std::env::var("DIRECT_LINKS").unwrap().split_whitespace() { println!("{link}\n    {:?}", files(&http, link).await); }
    }

    #[test]
    fn only_links_to_the_internet() {
        for ok in ["https://github.com/a/b", "https://files.example.com:443/x.zip", " https://例え.jp/x.zip "] { assert!(check(ok).is_ok(), "{ok}"); }
        for no in ["http://github.com/a/b", "file:///C:/x.zip", "https://localhost/x.zip", "https://127.0.0.1/x.zip", "https://2130706433/x.zip", "https://0x7f.1/x.zip", "https://[::1]/x.zip", "https://[::ffff:10.0.0.1]/x.zip",
            "https://router/x.zip", "https://nas.local/x.zip", "https://a.internal/x.zip", "https://me:pw@github.com/x.zip", "https://github.com:8443/x.zip", "https://localhost./x.zip", "x.zip", ""] { assert!(check(no).is_err(), "{no}"); }
        for ip in ["127.0.0.1", "10.1.2.3", "192.168.1.1", "172.20.0.1", "169.254.169.254", "100.64.0.1", "0.0.0.0", "::1", "fd00::1", "fe80::1", "::ffff:192.168.0.1"] { assert!(local(ip.parse().unwrap()), "{ip}"); }
        for ip in ["140.82.121.4", "2606:50c0:8000::153"] { assert!(!local(ip.parse().unwrap()), "{ip}"); }
    }

    #[test]
    fn a_redirect_stays_with_its_site() {
        let to = |a: &str, b: &str| belongs(&Url::parse(a).unwrap(), &Url::parse(b).unwrap());
        for (a, b) in [("https://github.com/a/b/releases/download/v1/x.zip", "https://release-assets.githubusercontent.com/x"), ("https://github.com/a/b/archive/x.zip", "https://codeload.github.com/a/b/zip/x"),
            ("https://www.dropbox.com/s/1/x.zip?dl=1", "https://uc1.dl.dropboxusercontent.com/x"), ("https://huggingface.co/a/b/resolve/main/x.zip", "https://cas-bridge.xethub.hf.co/x"),
            ("https://drive.google.com/uc?id=1", "https://drive.usercontent.google.com/download?id=1"), ("https://dl.example.co.uk/x.zip", "https://cdn.example.co.uk/x.zip")] { assert!(to(a, b), "{a} {b}"); }
        for (a, b) in [("https://github.com/a/x.zip", "https://evil.com/x.zip"), ("https://github.com/a/x.zip", "https://evilgithub.com/x.zip"), ("https://github.com/a/x.zip", "http://github.com/x.zip"), ("https://example.com/x.zip", "https://127.0.0.1/x.zip"),
            ("https://dl.example.co.uk/x.zip", "https://other.co.uk/x.zip"), ("https://drive.google.com/uc?id=1", "https://accounts.google.com/x")] { assert!(!to(a, b), "{a} {b}"); }
    }

    #[test]
    fn every_link_of_a_request_is_checked() {
        let mut req = QueueRequest { url: "https://github.com/a/b/releases/download/v1/x.zip".into(), ..Default::default() };
        assert!(allow(&req).is_ok());
        req.then = vec![crate::queue::AltFile { url: "http://192.168.0.1/x.zip".into(), ..Default::default() }];
        assert!(allow(&req).is_err());
        // GameBanana's go by their number, and a file on this PC has no link
        assert!(allow(&QueueRequest { file_id: 5, ..Default::default() }).is_ok() && allow(&QueueRequest { local_path: Some("C:/x.zip".into()), ..Default::default() }).is_ok());
        assert!(allow(&QueueRequest::default()).is_err());
    }
}
