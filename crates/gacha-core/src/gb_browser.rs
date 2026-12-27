//! Signing in to GameBanana with the session a browser already has (docs/gb-account.md, "Sign-in through the
//! browser"). Only Firefox and browsers built on it (Zen, LibreWolf, Waterfox, Floorp) keep their cookies where another
//! app on the PC can read them. Chrome and Edge encrypt theirs so that only they can read them back (app-bound
//! encryption, version 127 and later), and gachamod leaves that alone. Only gamebanana.com cookies are read, only
//! after a click on Sign in, and the browser's files are never written: the cookie database is read from a copy that
//! is deleted right after. Owner: ACCOUNT area.

use crate::gb_account::cookie_header;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// A browser built on Firefox: its name and its folder under %APPDATA%, which holds profiles.ini.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Browser {
    pub name: &'static str,
    dir: &'static str,
    /// The same folder on Linux, under the home folder: the plain install, then flatpak and snap.
    linux: &'static [&'static str],
    /// How its link handler's ProgId starts, lowercased ("FirefoxURL-308046B0AF4A39CB").
    prog: &'static str,
}

const BROWSERS: [Browser; 5] = [
    Browser { name: "Firefox", dir: "Mozilla/Firefox", prog: "firefox",
        linux: &[".mozilla/firefox", ".config/mozilla/firefox", ".var/app/org.mozilla.firefox/.mozilla/firefox", "snap/firefox/common/.mozilla/firefox"] },
    Browser { name: "Zen", dir: "zen", prog: "zen", linux: &[".zen", ".var/app/app.zen_browser.zen/.zen"] },
    Browser { name: "LibreWolf", dir: "librewolf", prog: "librewolf", linux: &[".librewolf", ".var/app/io.gitlab.librewolf-community/.librewolf"] },
    Browser { name: "Waterfox", dir: "Waterfox", prog: "waterfox", linux: &[".waterfox", ".var/app/net.waterfox.waterfox/.waterfox"] },
    Browser { name: "Floorp", dir: "Floorp", prog: "floorp", linux: &[".floorp", ".var/app/one.ablaze.floorp/.floorp"] },
];

/// One profile folder of one browser.
#[derive(Debug, Clone, PartialEq)]
pub struct Profile { pub browser: &'static str, pub dir: PathBuf }

/// A GameBanana cookie set found in a profile, not yet checked with GameBanana.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub browser: &'static str,
    pub profile: PathBuf,
    /// The Cookie header for gamebanana.com.
    pub header: String,
    /// What that browser calls itself, sent with the session's requests. None when the profile doesn't say.
    pub user_agent: Option<String>,
}

/// The browser that opens web links, when it's built on Firefox. None for Chrome, Edge and the rest.
pub fn default_browser() -> Option<Browser> {
    let prog = default_prog_id()?.to_ascii_lowercase();
    // Windows names the handler "FirefoxURL-..."; Linux names a desktop entry ("org.mozilla.firefox.desktop")
    BROWSERS.into_iter().find(|b| if cfg!(windows) { prog.starts_with(b.prog) } else { prog.contains(b.prog) })
}

#[cfg(windows)]
fn default_prog_id() -> Option<String> {
    use crate::registry::{open, Hive};
    let base = r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https";
    // newer Windows 11 builds keep the choice under UserChoiceLatest
    [format!(r"{base}\UserChoiceLatest\ProgId"), format!(r"{base}\UserChoiceLatest"), format!(r"{base}\UserChoice")]
        .iter()
        .find_map(|k| open(Hive::User, k)?.text("ProgId").filter(|v| !v.is_empty()))
}

/// Linux: the desktop entry that opens web links, as `xdg-settings` reports it.
#[cfg(not(windows))]
fn default_prog_id() -> Option<String> {
    let out = std::process::Command::new("xdg-settings").args(["get", "default-web-browser"]).stdin(std::process::Stdio::null()).output().ok()?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|s| !s.is_empty())
}

/// The folders that may hold a browser's profiles.ini: one under %APPDATA% on Windows, a few under the home folder
/// on Linux.
fn roots(b: Browser) -> Vec<PathBuf> {
    // a sandbox copy (sandbox.rs) never reads the player's own browsers: it signs in through its own window
    if cfg!(windows) { return crate::sandbox::env_dir("APPDATA").map(|a| a.join(b.dir)).into_iter().collect(); }
    crate::wine::home().map(|h| b.linux.iter().map(|rel| h.join(rel)).collect()).unwrap_or_default()
}

/// Every profile of every Firefox-like browser on the PC: the default browser's first, and each browser's own default
/// profile before its others.
pub fn profiles() -> Vec<Profile> {
    let first = default_browser();
    let mut order: Vec<Browser> = first.into_iter().collect();
    order.extend(BROWSERS.into_iter().filter(|b| Some(*b) != first));
    order.into_iter().flat_map(profiles_of).collect()
}

/// One browser's profiles.
pub fn profiles_of(browser: Browser) -> Vec<Profile> {
    roots(browser).iter().flat_map(|root| profile_dirs(root)).map(|dir| Profile { browser: browser.name, dir }).collect()
}

/// The profile folders profiles.ini under `root` lists that exist. The profile each install opens (`[Install...]`
/// `Default=`) comes first, then the one marked `Default=1`, then the rest.
fn profile_dirs(root: &Path) -> Vec<PathBuf> {
    let Ok(text) = std::fs::read_to_string(root.join("profiles.ini")) else { return Vec::new() };
    let mut sections: Vec<(String, BTreeMap<String, String>)> = Vec::new();
    for line in text.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            sections.push((name.to_string(), BTreeMap::new()));
        } else if let (Some((k, v)), Some((_, map))) = (line.split_once('='), sections.last_mut()) {
            map.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    let at = |path: &str, relative: bool| if relative { root.join(path) } else { PathBuf::from(path) };
    let mut out: Vec<PathBuf> = Vec::new();
    let mut add = |p: PathBuf| if p.is_dir() && !out.contains(&p) { out.push(p) };
    for (name, map) in &sections {
        if let (true, Some(d)) = (name.starts_with("Install"), map.get("Default")) { add(at(d, true)); }
    }
    let profiles = sections.iter().filter(|(n, _)| n.starts_with("Profile")).map(|(_, m)| m);
    let (marked, rest): (Vec<_>, Vec<_>) = profiles.partition(|m| m.get("Default").map(String::as_str) == Some("1"));
    for map in marked.into_iter().chain(rest) {
        if let Some(p) = map.get("Path") { add(at(p, map.get("IsRelative").map(String::as_str) != Some("0"))); }
    }
    out
}

/// The folders to watch for a sign-in: the profile (cookies.sqlite and its WAL) and its session store.
fn watch_dirs(profile: &Path) -> [PathBuf; 2] { [profile.to_path_buf(), profile.join("sessionstore-backups")] }

/// Watch these profiles' cookie files and call `changed` with each one that changes, until the returned watcher is
/// dropped. None when no folder could be watched.
pub fn watch(profiles: &[Profile], changed: impl Fn(PathBuf) + Send + 'static) -> Option<notify::RecommendedWatcher> {
    use notify::{RecursiveMode, Watcher};
    let mut w = notify::recommended_watcher(move |r: notify::Result<notify::Event>| {
        if let Ok(e) = r { e.paths.into_iter().filter(|p| is_cookie_file(p)).for_each(&changed); }
    }).ok()?;
    let mut any = false;
    for p in profiles { for d in watch_dirs(&p.dir) { any |= w.watch(&d, RecursiveMode::NonRecursive).is_ok(); } }
    any.then_some(w)
}

/// A file whose change can mean new cookies.
pub fn is_cookie_file(path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    name.starts_with("cookies.sqlite") || name.starts_with("recovery.jsonlz4") || name == "sessionstore.jsonlz4"
}

/// The GameBanana cookie sets in these profiles, one per container (default container first). `scratch` is a folder
/// of the app's for the short-lived copy of each cookie database.
pub fn candidates(profiles: &[Profile], scratch: &Path) -> Vec<Candidate> {
    let mut out = Vec::new();
    for p in profiles {
        let mut jars: BTreeMap<u32, Vec<(String, String)>> = BTreeMap::new();
        // the session store after the database: a name in both is the newer session cookie
        for (container, name, value) in stored_cookies(&p.dir, scratch).into_iter().chain(session_cookies(&p.dir)) {
            let jar = jars.entry(container).or_default();
            jar.retain(|(n, _)| *n != name);
            jar.push((name, value));
        }
        let user_agent = user_agent(&p.dir);
        for jar in jars.values() {
            let header = cookie_header(jar.iter().map(|(n, v)| (n.as_str(), v.as_str())));
            if !header.is_empty() {
                out.push(Candidate { browser: p.browser, profile: p.dir.clone(), header, user_agent: user_agent.clone() });
            }
        }
    }
    out
}

fn is_gamebanana(host: &str) -> bool {
    let h = host.trim_start_matches('.').to_ascii_lowercase();
    h == "gamebanana.com"
}

/// Which container a cookie belongs to, from Firefox's origin attributes. None for one a gamebanana.com page wouldn't
/// get: a private window's, or one kept for another site (partitioned or first-party isolated).
fn container_of(user_context: u32, private: u32, partition: &str, first_party: &str) -> Option<u32> {
    if private != 0 { return None; }
    if !first_party.is_empty() && !is_gamebanana(first_party) { return None; }
    if !partition.is_empty() {
        // "(https,gamebanana.com)", maybe with a port or a flag after the site, and percent-encoded in the database
        let key = partition.replace("%28", "(").replace("%29", ")").replace("%2C", ",").replace("%2c", ",");
        if !is_gamebanana(key.trim_matches(['(', ')']).split(',').nth(1).unwrap_or_default()) { return None; }
    }
    Some(user_context)
}

/// `^userContextId=1&partitionKey=%28https%2Cgamebanana.com%29`, as the cookie database writes origin attributes.
fn container_of_suffix(attrs: &str) -> Option<u32> {
    let mut parts = BTreeMap::new();
    for kv in attrs.trim_start_matches('^').split('&').filter(|s| !s.is_empty()) {
        let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
        parts.insert(k, v);
    }
    let num = |k: &str| parts.get(k).and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
    container_of(num("userContextId"), num("privateBrowsingId"), parts.get("partitionKey").copied().unwrap_or(""), parts.get("firstPartyDomain").copied().unwrap_or(""))
}

/// A folder that is deleted when this goes out of scope.
struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); }
}

/// The gamebanana.com cookies Firefox saved to disk (the ones with an expiry date), as (container, name, value). The
/// database and its WAL are copied first: Firefox keeps the file open, and the copy can't disturb it.
fn stored_cookies(profile: &Path, scratch: &Path) -> Vec<(u32, String, String)> {
    let db = profile.join("cookies.sqlite");
    if !db.is_file() { return Vec::new(); }
    let dir = Scratch(scratch.join(format!("read-{}", crate::library::new_id())));
    let read = || -> Option<Vec<(u32, String, String)>> {
        std::fs::create_dir_all(&dir.0).ok()?;
        let copy = dir.0.join("cookies.sqlite");
        std::fs::copy(&db, &copy).ok()?;
        let wal = profile.join("cookies.sqlite-wal");
        if wal.is_file() { std::fs::copy(&wal, dir.0.join("cookies.sqlite-wal")).ok()?; }
        let conn = rusqlite::Connection::open(&copy).ok()?;
        let mut q = conn.prepare("SELECT originAttributes, name, value FROM moz_cookies WHERE host IN ('gamebanana.com', '.gamebanana.com')").ok()?;
        let rows = q.query_map([], |r| Ok((r.get::<_, Option<String>>(0)?.unwrap_or_default(), r.get::<_, String>(1)?, r.get::<_, String>(2)?))).ok()?;
        let found: Vec<(u32, String, String)> = rows.flatten().filter_map(|(attrs, n, v)| Some((container_of_suffix(&attrs)?, n, v))).collect();
        Some(found)
    };
    let out = read().unwrap_or_default();
    drop(dir);
    out
}

/// The gamebanana.com cookies that last only while the browser runs, from its session store (written every few
/// seconds). `recovery.jsonlz4` while Firefox runs, `sessionstore.jsonlz4` after it closed with session restore on.
fn session_cookies(profile: &Path) -> Vec<(u32, String, String)> {
    let files = [profile.join("sessionstore-backups").join("recovery.jsonlz4"), profile.join("sessionstore.jsonlz4")];
    let Some(json) = files.iter().find_map(|f| mozlz4(&std::fs::read(f).ok()?)) else { return Vec::new() };
    let Ok(v) = serde_json::from_slice::<Value>(&json) else { return Vec::new() };
    session_cookies_from(&v)
}

fn session_cookies_from(v: &Value) -> Vec<(u32, String, String)> {
    let s = |c: &Value, k: &str| c.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    v.get("cookies").and_then(Value::as_array).into_iter().flatten()
        .filter(|c| is_gamebanana(&s(c, "host")))
        .filter_map(|c| {
            let a = c.get("originAttributes").unwrap_or(&Value::Null);
            let num = |k: &str| a.get(k).and_then(Value::as_u64).unwrap_or(0) as u32;
            let text = |k: &str| a.get(k).and_then(Value::as_str).unwrap_or_default();
            let container = container_of(num("userContextId"), num("privateBrowsingId"), text("partitionKey"), text("firstPartyDomain"))?;
            Some((container, s(c, "name"), s(c, "value")))
        })
        .collect()
}

/// Firefox's compressed JSON: "mozLz40\0", the size as four little-endian bytes, then one LZ4 block.
fn mozlz4(bytes: &[u8]) -> Option<Vec<u8>> {
    let rest = bytes.strip_prefix(b"mozLz40\0")?;
    let size = u32::from_le_bytes(rest.get(..4)?.try_into().ok()?) as usize;
    if size > 512 << 20 { return None; }
    lz4_flex::block::decompress(&rest[4..], size).ok()
}

/// What this profile's browser sends as its User-Agent, from the Gecko version of the install that last opened it.
fn user_agent(profile: &Path) -> Option<String> {
    let compat = std::fs::read_to_string(profile.join("compatibility.ini")).ok()?;
    let val = |key: &str| compat.lines().find_map(|l| l.trim().strip_prefix(key)?.strip_prefix('=').map(str::trim).map(String::from));
    let major = |v: &str| v.split(['.', '_', '/']).next().and_then(|m| m.parse::<u32>().ok());
    let gecko = val("LastPlatformDir")
        .and_then(|d| std::fs::read_to_string(Path::new(&d).join("platform.ini")).ok())
        .and_then(|p| p.lines().find_map(|l| l.trim().strip_prefix("Milestone=").and_then(major)))
        // Firefox's own version is its Gecko version; forks number themselves (Zen is 1.x)
        .or_else(|| val("LastVersion").as_deref().and_then(major).filter(|m| *m >= 100))?;
    Some(format!("Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:{gecko}.0) Gecko/20100101 Firefox/{gecko}.0"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp() -> PathBuf {
        let d = std::env::temp_dir().join(format!("gachamod-gbb-{}", crate::library::new_id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn profiles_ini_puts_the_installs_default_first() {
        let root = temp();
        for p in ["Profiles/a.default", "Profiles/b.default-release", "Profiles/c.other"] { std::fs::create_dir_all(root.join(p)).unwrap(); }
        std::fs::write(root.join("profiles.ini"), "[Install308046B0AF4A39CB]\nDefault=Profiles/b.default-release\nLocked=1\n\n\
            [Profile1]\nName=other\nIsRelative=1\nPath=Profiles/c.other\n\n[Profile0]\nName=default\nIsRelative=1\nPath=Profiles/a.default\nDefault=1\n\n\
            [Profile2]\nName=gone\nIsRelative=1\nPath=Profiles/missing\n\n[General]\nStartWithLastProfile=1\n").unwrap();
        let got: Vec<String> = profile_dirs(&root).iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(got, ["b.default-release", "a.default", "c.other"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn origin_attributes_keep_containers_and_drop_other_sites() {
        assert_eq!(container_of_suffix(""), Some(0));
        assert_eq!(container_of_suffix("^userContextId=2"), Some(2));
        // Cloudflare's cookie, partitioned under GameBanana itself (seen Dec 2026)
        assert_eq!(container_of_suffix("^partitionKey=%28https%2Cgamebanana.com%29"), Some(0));
        assert_eq!(container_of_suffix("^partitionKey=%28https%2Cexample.com%29"), None);
        assert_eq!(container_of_suffix("^privateBrowsingId=1"), None);
        assert_eq!(container_of_suffix("^firstPartyDomain=example.com"), None);
    }

    #[test]
    fn the_cookie_database_is_read_from_a_copy() {
        let (profile, scratch) = (temp(), temp());
        let conn = rusqlite::Connection::open(profile.join("cookies.sqlite")).unwrap();
        conn.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE moz_cookies (id INTEGER PRIMARY KEY, originAttributes TEXT NOT NULL DEFAULT '', \
            name TEXT, value TEXT, host TEXT, path TEXT, expiry INTEGER);
            INSERT INTO moz_cookies (originAttributes, name, value, host, path) VALUES
              ('', 'rmc', 'abc', '.gamebanana.com', '/'),
              ('^userContextId=3', 'sess', 'c3', 'gamebanana.com', '/'),
              ('', 'other', 'x', '.example.com', '/'),
              ('', 'img', 'y', 'images.gamebanana.com', '/');").unwrap();
        // still open, as Firefox keeps it: the rows sit in the WAL
        assert_eq!(stored_cookies(&profile, &scratch), vec![(0, "rmc".into(), "abc".into()), (3, "sess".into(), "c3".into())]);
        assert_eq!(std::fs::read_dir(&scratch).unwrap().count(), 0, "the copy is deleted");
        drop(conn);
        let _ = std::fs::remove_dir_all(&profile);
        let _ = std::fs::remove_dir_all(&scratch);
    }

    #[test]
    fn session_store_cookies_are_read_and_override_saved_ones() {
        let store = serde_json::json!({ "cookies": [
            { "host": ".gamebanana.com", "name": "sess", "value": "live", "originAttributes": { "userContextId": 0, "privateBrowsingId": 0, "partitionKey": "" } },
            { "host": "gamebanana.com", "name": "rmc", "value": "new", "originAttributes": {} },
            { "host": ".example.com", "name": "x", "value": "y" },
            { "host": ".gamebanana.com", "name": "p", "value": "z", "originAttributes": { "privateBrowsingId": 1 } },
        ] });
        let json = serde_json::to_vec(&store).unwrap();
        let mut file = b"mozLz40\0".to_vec();
        file.extend((json.len() as u32).to_le_bytes());
        file.extend(lz4_flex::block::compress(&json));
        let profile = temp();
        std::fs::create_dir_all(profile.join("sessionstore-backups")).unwrap();
        std::fs::write(profile.join("sessionstore-backups/recovery.jsonlz4"), &file).unwrap();
        assert_eq!(session_cookies(&profile), vec![(0, "sess".into(), "live".into()), (0, "rmc".into(), "new".into())]);
        let scratch = temp();
        let c = candidates(&[Profile { browser: "Firefox", dir: profile.clone() }], &scratch);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].header, "sess=live; rmc=new");
        assert_eq!(mozlz4(b"not lz4"), None);
        let _ = std::fs::remove_dir_all(&profile);
        let _ = std::fs::remove_dir_all(&scratch);
    }

    #[test]
    fn the_user_agent_follows_the_gecko_version() {
        let (profile, install) = (temp(), temp());
        std::fs::write(install.join("platform.ini"), "[Build]\nMilestone=161.0.1\n").unwrap();
        std::fs::write(profile.join("compatibility.ini"), format!("[Compatibility]\nLastVersion=1.17.9b_20261130/20261130\nLastPlatformDir={}\n", install.display())).unwrap();
        assert_eq!(user_agent(&profile).as_deref(), Some("Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:161.0) Gecko/20100101 Firefox/161.0"));
        // no platform.ini: Firefox's own version will do, a fork's won't
        std::fs::remove_file(install.join("platform.ini")).unwrap();
        assert_eq!(user_agent(&profile), None);
        std::fs::write(profile.join("compatibility.ini"), "[Compatibility]\nLastVersion=145.0_20261001/20261001\n").unwrap();
        assert!(user_agent(&profile).unwrap().contains("Firefox/145.0"));
        let _ = std::fs::remove_dir_all(&profile);
        let _ = std::fs::remove_dir_all(&install);
    }

    #[test]
    fn cookie_files_are_told_apart() {
        for f in ["cookies.sqlite", "cookies.sqlite-wal", "recovery.jsonlz4", "recovery.jsonlz4.tmp", "sessionstore.jsonlz4"] { assert!(is_cookie_file(Path::new(f)), "{f}"); }
        for f in ["places.sqlite", "prefs.js", "recovery.baklz4"] { assert!(!is_cookie_file(Path::new(f)), "{f}"); }
    }
}
