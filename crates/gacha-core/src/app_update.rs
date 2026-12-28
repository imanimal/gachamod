//! gachamod's own updates: version numbers and what the About section shows. Owner: SYSTEM area.
//!
//! Finding, downloading and installing an update is Tauri's updater (src-tauri commands/app.rs): it reads the
//! `latest.json` of the release GitHub marks Latest and only installs an installer signed with the release key.
//! Whatever version that release has is the version every copy should run: a different version, higher or lower, is
//! an update (`is_update`). What kind of change it is comes from the `gachamod` object in latest.json (`Meta`).

use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

/// The repo whose releases carry gachamod's installers.
pub const REPO: &str = "imanimal/gachamod";
/// The setting for automatic updates: "1" (or unset) downloads and installs them, "tell" only says a new version is
/// out, "0" never looks by itself.
pub const SETTING: &str = "app.updateCheck";

/// What gachamod does about its own updates by itself, from the `SETTING` value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoMode { Install, Tell, Off }

impl AutoMode {
    pub fn from_setting(v: Option<&str>) -> Self {
        match v { Some("0") => Self::Off, Some("tell") => Self::Tell, _ => Self::Install }
    }
}

// ── versions ──

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version { pub major: u64, pub minor: u64, pub patch: u64, pub pre: Vec<String> }

/// "1.2.3", "v1.2", "1.2.3-beta.2+build" (build metadata is ignored). None for anything else.
pub fn parse_version(s: &str) -> Option<Version> {
    let s = s.trim().trim_start_matches(['v', 'V']);
    let s = s.split('+').next()?;
    let (core, pre) = match s.split_once('-') { Some((c, p)) => (c, Some(p)), None => (s, None) };
    let mut nums = core.split('.').map(|n| n.parse::<u64>().ok());
    let major = nums.next()??;
    let minor = nums.next().unwrap_or(Some(0))?;
    let patch = nums.next().unwrap_or(Some(0))?;
    if nums.next().is_some() { return None; }
    let pre = match pre {
        Some(p) if p.is_empty() => return None,
        Some(p) => p.split('.').map(str::to_string).collect(),
        None => Vec::new(),
    };
    Some(Version { major, minor, patch, pre })
}

impl Ord for Version {
    fn cmp(&self, o: &Self) -> Ordering {
        (self.major, self.minor, self.patch).cmp(&(o.major, o.minor, o.patch)).then_with(|| {
            // a release is newer than its pre-releases; pre-release parts compare numbers as numbers
            match (self.pre.is_empty(), o.pre.is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                _ => {
                    for (a, b) in self.pre.iter().zip(&o.pre) {
                        let c = match (a.parse::<u64>(), b.parse::<u64>()) {
                            (Ok(x), Ok(y)) => x.cmp(&y),
                            (Ok(_), Err(_)) => Ordering::Less,
                            (Err(_), Ok(_)) => Ordering::Greater,
                            _ => a.cmp(b),
                        };
                        if c != Ordering::Equal { return c; }
                    }
                    self.pre.len().cmp(&o.pre.len())
                }
            }
        })
    }
}
impl PartialOrd for Version { fn partial_cmp(&self, o: &Self) -> Option<Ordering> { Some(self.cmp(o)) } }

/// True when `latest` is a newer version than `current`. False when either can't be read. Not for gachamod's own
/// updates, which go to whatever version the Latest release has (`is_update`).
pub fn is_newer(latest: &str, current: &str) -> bool {
    matches!((parse_version(latest), parse_version(current)), (Some(l), Some(c)) if l > c)
}

/// The Latest release has another version than this copy, higher or lower. That decides only where the feed names no build.
pub fn is_update(latest: &str, current: &str) -> bool {
    let norm = |s: &str| s.trim().trim_start_matches(['v', 'V']).to_string();
    norm(latest) != norm(current)
}

// ── what latest.json says about a release ──

/// What a release is to the copies that get it. Decides the wording: a revert reads "going back to", never as an
/// upgrade.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind { #[default] Next, Fix, Revert }

impl Kind {
    fn parse(s: &str) -> Option<Self> {
        match s { "next" => Some(Self::Next), "fix" => Some(Self::Fix), "revert" => Some(Self::Revert), _ => None }
    }
}

/// The `gachamod` object scripts/release.mjs writes into latest.json next to Tauri's fields, which Tauri ignores:
/// `"gachamod": { "kind": "next" | "fix" | "revert", "force": false, "published": 1764950400, "build": 7 }`.
/// Anything missing or unreadable reads as not given (older releases have no such object).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Meta {
    pub kind: Option<Kind>,
    /// Install without asking, even with updates set to only tell. Updates turned off still never look.
    pub force: bool,
    /// When the release became the one to run, in unix seconds.
    pub published: Option<i64>,
    /// Which build it is (`crate::BUILD`). Releases before 2026-12-27 have none and go by their version.
    pub build: Option<u32>,
}

impl Meta {
    /// Read from the whole latest.json.
    pub fn from_feed(json: &serde_json::Value) -> Self {
        let Some(m) = json.get("gachamod") else { return Self::default() };
        Meta {
            kind: m.get("kind").and_then(|k| k.as_str()).and_then(Kind::parse),
            force: m.get("force").and_then(|f| f.as_bool()).unwrap_or(false),
            published: m.get("published").and_then(|p| p.as_i64()),
            build: m.get("build").and_then(|b| b.as_u64()).and_then(|b| b.try_into().ok()),
        }
    }

    /// This release is one for a copy running `build` of `current`: a newer build, whatever its version is called. An older one only
    /// when the feed says it goes back: a newer gachamod that somebody installed by hand (a test release, which isn't Latest) isn't
    /// pulled back to the last one.
    pub fn moves(&self, latest: &str, current: &str, build: u32) -> bool {
        match self.build {
            Some(b) => b > build || (b < build && self.kind == Some(Kind::Revert)),
            None => is_update(latest, current) && !(is_newer(current, latest) && matches!(self.kind, Some(Kind::Next | Kind::Fix))),
        }
    }

    /// (it is newer than this copy, it is older)
    fn side(&self, latest: &str, current: &str, build: u32) -> (bool, bool) {
        match self.build { Some(b) => (b > build, b < build), None => (is_newer(latest, current), is_newer(current, latest)) }
    }

    /// The kind to show on a copy running `current`. Without one in the feed, a lower version is a revert. A revert
    /// to a version higher than this copy (one that missed updates) still moves it forward, so it reads as one.
    pub fn kind_for(&self, latest: &str, current: &str, build: u32) -> Kind {
        let (newer, older) = self.side(latest, current, build);
        match self.kind {
            Some(Kind::Revert) if newer => Kind::Next,
            Some(k) => k,
            None if older => Kind::Revert,
            None => Kind::Next,
        }
    }
}

// ── what the About section shows ──

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    /// "0.2.0", without a leading v.
    pub version: String,
    pub name: String,
    /// The release page.
    pub url: String,
    /// Release notes (Markdown as written on GitHub).
    pub notes: String,
    pub published_at: Option<String>,
    /// What the change is to this copy (`Meta::kind_for`).
    #[serde(default)]
    pub kind: Kind,
    /// It installs without asking (`Meta::force`).
    #[serde(default)]
    pub force: bool,
}

impl Release {
    pub fn new(version: &str, notes: Option<&str>, published_at: Option<String>) -> Self {
        let version = version.trim().trim_start_matches(['v', 'V']).to_string();
        Release {
            name: format!("gachamod {version}"),
            url: release_page(&version),
            notes: notes.unwrap_or_default().trim().to_string(),
            published_at,
            version,
            kind: Kind::Next,
            force: false,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheck {
    pub current: String,
    /// The update feed answered.
    pub reachable: bool,
    /// The Latest release is another one than this copy. Its version can be the same.
    pub available: bool,
    /// That version is downloaded and checked: it installs when gachamod closes, or right away on Restart.
    pub ready: bool,
    pub release: Option<Release>,
}

/// The GitHub page of a release ("0.2.0" -> .../releases/tag/v0.2.0).
pub fn release_page(version: &str) -> String {
    format!("https://github.com/{REPO}/releases/tag/v{}", version.trim_start_matches(['v', 'V']))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        assert!(is_newer("0.2.0", "0.1.0"));
        assert!(is_newer("v1.0.0", "0.9.9"));
        assert!(is_newer("0.10.0", "0.9.0"), "numbers, not text");
        assert!(is_newer("1.0.0", "1.0.0-beta.2"));
        assert!(is_newer("1.0.0-beta.10", "1.0.0-beta.2"));
        assert!(is_newer("1.0.0-rc.1", "1.0.0-beta.9"));
        assert!(is_newer("1.0.0-beta.1", "1.0.0-beta"));
        assert!(is_newer("1.1", "1.0.9"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.1.0+build.5", "0.1.0"));
        assert!(!is_newer("0.1.0", "0.2.0"));
        assert!(!is_newer("1.0.0-beta", "1.0.0"));
        assert!(!is_newer("nightly", "0.1.0"));
        assert!(!is_newer("1.2.3.4", "0.1.0"));
    }

    #[test]
    fn any_other_version_is_an_update() {
        assert!(is_update("1.0.0-alpha", "0.1.1-beta.23"));
        assert!(is_update("1.0.0-alpha", "1.0.1"), "going back counts");
        assert!(is_update("1.0.0+2", "1.0.0"));
        assert!(!is_update("v1.0.0-alpha", "1.0.0-alpha"));
    }

    #[test]
    fn a_newer_copy_installed_by_hand_stays() {
        let feed = |kind| Meta { kind, ..Meta::default() };
        for k in [Kind::Next, Kind::Fix] {
            assert!(!feed(Some(k)).moves("1.0.0-alpha.3", "1.0.0-alpha.4", 5), "{k:?}");
            assert!(feed(Some(k)).moves("1.0.0-alpha.4", "1.0.0-alpha.3", 5), "{k:?}");
        }
        assert!(feed(Some(Kind::Revert)).moves("1.0.0-alpha.3", "1.0.0-alpha.4", 5), "a release that was taken back");
        assert!(feed(None).moves("1.0.0-alpha.3", "1.0.0-alpha.4", 5), "older feeds say nothing about it");
        assert!(!feed(Some(Kind::Revert)).moves("1.0.0-alpha.4", "1.0.0-alpha.4", 5));
    }

    /// The owner (2026-12-27): the version is "public facing" and "what i want it to be", and updates go by a hidden id.
    #[test]
    fn the_build_decides_and_the_version_is_only_a_name() {
        let feed = |build, kind| Meta { build: Some(build), kind: Some(kind), ..Meta::default() };
        for latest in ["1.0.0", "0.9.0", "2.0.0"] {
            assert!(feed(6, Kind::Next).moves(latest, "1.0.0", 5), "{latest}: a newer build");
            assert!(!feed(5, Kind::Next).moves(latest, "1.0.0", 5), "{latest}: this one");
            assert!(!feed(4, Kind::Next).moves(latest, "1.0.0", 5), "{latest}: an older one");
            assert!(feed(4, Kind::Revert).moves(latest, "1.0.0", 5) && !feed(5, Kind::Revert).moves(latest, "1.0.0", 5), "{latest}: going back");
            assert_eq!([feed(6, Kind::Next), feed(4, Kind::Revert), feed(6, Kind::Revert)].map(|m| m.kind_for(latest, "1.0.0", 5)), [Kind::Next, Kind::Revert, Kind::Next], "{latest}");
        }
        assert!(crate::BUILD > 0 && crate::build_id().ends_with(&format!("+{}", crate::BUILD)));
    }

    #[test]
    fn reads_the_release_meta() {
        let feed = serde_json::json!({
            "version": "1.0.0-alpha", "notes": "", "pub_date": "2026-12-05T00:00:00Z",
            "platforms": { "windows-x86_64": { "signature": "s", "url": "https://example.com/a.exe" } },
            "gachamod": { "kind": "revert", "force": true, "published": 1764950400, "build": 7 },
        });
        let m = Meta::from_feed(&feed);
        assert_eq!(m, Meta { kind: Some(Kind::Revert), force: true, published: Some(1764950400), build: Some(7) });
        let m = Meta { build: None, ..m };
        assert_eq!(m.kind_for("1.0.0-alpha", "1.0.1", 5), Kind::Revert);
        assert_eq!(m.kind_for("1.0.0-alpha", "0.1.1-beta.23", 5), Kind::Next, "a copy that missed updates moves forward");

        let old = Meta::from_feed(&serde_json::json!({ "version": "0.1.1" }));
        assert_eq!(old, Meta::default());
        assert_eq!(old.kind_for("0.1.0", "0.2.0", 5), Kind::Revert);
        assert_eq!(old.kind_for("0.3.0", "0.2.0", 5), Kind::Next);

        let odd = Meta::from_feed(&serde_json::json!({ "gachamod": { "kind": "sideways", "force": "yes" } }));
        assert_eq!(odd, Meta::default());
        assert_eq!(Meta { kind: Some(Kind::Fix), ..Meta::default() }.kind_for("0.9.0", "1.0.0", 5), Kind::Fix);
    }

    #[test]
    fn release_names_and_pages() {
        let r = Release::new("v0.2.0", Some("  Fixes and a new theme.\n"), None);
        assert_eq!(r.version, "0.2.0");
        assert_eq!(r.name, "gachamod 0.2.0");
        assert_eq!(r.url, "https://github.com/imanimal/gachamod/releases/tag/v0.2.0");
        assert_eq!(r.notes, "Fixes and a new theme.");
        assert_eq!(Release::new("0.3.1", None, None).notes, "");
    }
}
