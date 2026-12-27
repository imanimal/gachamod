//! What gachamod learns without an update: the files of `curated/` on GitHub's main, read again while it's open.
//!
//! | file | says | read by |
//! |---|---|---|
//! | `fixes.json` | hashes a game update changed, pairs that turned out wrong | fixes/remote.rs |
//! | `rules.json` | changes that need more than a new hash, and hashes that need more said about them | fixes/rules.rs |
//! | `known-bad.json` | fixes, fixers and mods that break something | fixes/known_bad.rs |
//! | `characters.json` | new characters and outfits: names, whose hash is whose | remote_characters.rs |
//! | `games.json` | a game that came out: its GameBanana page and loader | remote_games.rs |
//! | `votes.json` | for how many players each fix worked | votes.rs |
//!
//! They change what gachamod knows, never a mod: what a fix may do is in the program, and so are the rules for making one (checked
//! ones only, a backup first). Nothing in them is a program, a command, a path or a link (games.json keeps its own short list). One
//! entry that doesn't fit refuses its file, and the copy read before it stays.
//!
//! **A file's form never changes once a release reads it.** Every copy of gachamod refuses a file with a field it doesn't know, so a
//! new field in `rules.json` would take all of it away from everyone who hasn't updated. A new field or a new kind of data goes in a
//! new file, and the old file goes on beside it. New games, fixers and sources in a file are fine: a copy that doesn't know the id
//! leaves that entry out. (`fixes.json` is the exception: 1.0.0-alpha.4 refuses it for a game other than gi, hsr, zzz, ww and ef.)
//! docs/game-updates.md says how the files are made. Owner: FIXES area.

use crate::db::Db;
use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

const BASE: &str = "https://raw.githubusercontent.com/imanimal/gachamod/main/curated";
/// How long an answer lasts. GitHub hands out a copy that is up to 5 minutes old.
const EVERY: i64 = 2 * 3600;
const STATE: &str = "patches.state";

#[derive(Clone, Copy, PartialEq)]
enum About { Fixes, Characters, Games, Votes }

/// `save` checks the file, keeps it and says whether it's news.
struct Feed { file: &'static str, max: usize, about: About, save: fn(&Db, &str) -> Result<bool> }

/// Fixes and mods to keep away from come first: they are what somebody waits for.
const FEEDS: [Feed; 6] = [
    Feed { file: "known-bad.json", max: crate::fixes::known_bad::MAX_BYTES, about: About::Fixes, save: crate::fixes::known_bad::save },
    Feed { file: "fixes.json", max: crate::fixes::remote::MAX_BYTES, about: About::Fixes, save: crate::fixes::remote::save },
    Feed { file: "rules.json", max: crate::fixes::rules::MAX_BYTES, about: About::Fixes, save: crate::fixes::rules::save },
    Feed { file: "characters.json", max: crate::remote_characters::MAX_BYTES, about: About::Characters, save: crate::remote_characters::save },
    Feed { file: "games.json", max: crate::remote_games::MAX_BYTES, about: About::Games, save: crate::remote_games::save },
    Feed { file: "votes.json", max: crate::votes::MAX_BYTES, about: About::Votes, save: crate::votes::save },
];

/// Take the copies read last, when the app starts.
pub fn load(db: &Db) {
    crate::remote_games::load(db);
    crate::fixes::remote::load(db);
    crate::fixes::rules::load(db);
    crate::fixes::known_bad::load(db);
    crate::remote_characters::load(db);
    crate::votes::load(db);
}

/// `app`: the version that asked. Another one may take a file this one refused, so it asks for all of them again.
/// `games`: when each game last changed (`games::stamp`). `tags`: what GitHub calls the copy of each file read last.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct State { app: String, at: i64, games: BTreeMap<String, String>, tags: BTreeMap<String, String> }

/// A look at GitHub that is due.
pub struct Ask { state: State }

/// What one of the files is on GitHub now. `Gone`: there is none.
enum Answer { Same, New { text: String, tag: Option<String> }, Gone, Lost }
pub struct Answers(Vec<Answer>);

/// What a look brought.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct News {
    /// GitHub was asked. False: that was a short while ago, and no game was updated since.
    pub asked: bool,
    /// Mods are worth checking again.
    pub fixes: bool,
    /// Mods can be another character's or outfit's now.
    pub characters: bool,
    pub games: bool,
    /// Players said more about the fixes.
    pub votes: bool,
    /// At least one file didn't come. The copies read before stay, and the next look asks again.
    pub offline: bool,
    /// Files that came and don't fit this version.
    pub refused: Vec<String>,
    /// When all of them last answered (unix seconds). None: never.
    pub at: Option<i64>,
}

fn state(db: &Db) -> Result<State> { Ok(db.setting_json(STATE)?.unwrap_or_default()) }

/// When GitHub last answered.
pub fn last(db: &Db) -> Option<i64> { state(db).ok().map(|s| s.at).filter(|t| *t > 0) }

/// Whether it's time to look: every 2 hours, at once when a game was updated since, and whenever the player asks (`now`).
pub fn due(db: &Db, now: bool) -> Result<Option<Ask>> {
    let mut state = state(db)?;
    let games: BTreeMap<String, String> = crate::games::GAMES.iter().filter_map(|g| Some((g.id.to_string(), crate::games::stamp(db, g)?))).collect();
    let since = crate::db::now() - state.at;
    let updated = games.iter().any(|(id, s)| state.games.get(id) != Some(s));
    if !now && !updated && (0..EVERY).contains(&since) && state.app == crate::APP_VERSION { return Ok(None); }
    if state.app != crate::APP_VERSION { state.tags.clear(); state.app = crate::APP_VERSION.into(); }
    state.games = games;
    Ok(Some(Ask { state }))
}

/// Ask GitHub for the files, all at once. One that is still what it was comes back as a line that says so.
pub async fn fetch(http: &reqwest::Client, ask: &Ask) -> Answers { fetch_from(http, BASE, ask).await }

async fn fetch_from(http: &reqwest::Client, base: &str, ask: &Ask) -> Answers {
    Answers(futures_util::future::join_all(FEEDS.iter().map(|f| async move {
        one(http, base, f, ask.state.tags.get(f.file)).await.unwrap_or(Answer::Lost)
    })).await)
}

async fn one(http: &reqwest::Client, base: &str, feed: &Feed, tag: Option<&String>) -> Result<Answer> {
    use reqwest::{header, StatusCode};
    let url = format!("{base}/{}", feed.file);
    let mut ask = http.get(&url).timeout(std::time::Duration::from_secs(20));
    if let Some(t) = tag { ask = ask.header(header::IF_NONE_MATCH, t); }
    let mut resp = ask.send().await?;
    // sent on to somewhere else: that isn't the file
    if resp.url().as_str() != url { return Err(Error::Decode(format!("{} moved to another address", feed.file))); }
    match resp.status() { StatusCode::NOT_MODIFIED => return Ok(Answer::Same), StatusCode::NOT_FOUND => return Ok(Answer::Gone), _ => {} }
    resp = resp.error_for_status()?;
    let tag = resp.headers().get(header::ETAG).and_then(|t| t.to_str().ok()).filter(|t| t.len() <= 200).map(String::from);
    let mut bytes = Vec::new();
    // one that is too big is refused for that (`save`), so nothing past the first byte too many is read
    while let Some(chunk) = resp.chunk().await? {
        bytes.extend_from_slice(&chunk);
        if bytes.len() > feed.max { break; }
    }
    Ok(Answer::New { text: String::from_utf8_lossy(&bytes).into_owned(), tag })
}

/// Keep what came.
pub fn take(db: &Db, ask: Ask, answers: Answers) -> Result<News> {
    let mut state = ask.state;
    let mut news = News { asked: true, ..Default::default() };
    for (feed, answer) in FEEDS.iter().zip(answers.0) {
        let (text, tag) = match answer {
            Answer::Same | Answer::Gone => continue,
            Answer::Lost => { news.offline = true; continue; }
            Answer::New { text, tag } => (text, tag),
        };
        match (feed.save)(db, &text) {
            Ok(false) => {}
            Ok(true) => match feed.about { About::Fixes => news.fixes = true, About::Characters => news.characters = true, About::Games => news.games = true, About::Votes => news.votes = true },
            Err(e) => { crate::logs::warn(format!("{} from GitHub was left out: {e}", feed.file)); news.refused.push(feed.file.into()); }
        }
        // a refused one too: it's asked for again once it changed, or by another version
        match tag { Some(t) => state.tags.insert(feed.file.into(), t), None => state.tags.remove(feed.file) };
    }
    if news.offline {
        // asked again soon, with everything that made this look due
        let before = self::state(db)?;
        (state.at, state.games) = (before.at, before.games);
    } else { state.at = crate::db::now(); }
    db.set_setting_json(STATE, &state)?;
    news.at = (state.at > 0).then_some(state.at);
    Ok(news)
}

// ── what the files have in common ──

/// A file's own check failed.
pub(crate) fn bad<T>(file: &str, what: &str) -> Result<T> { Err(Error::Invalid(format!("{file} was left out: {what}"))) }

/// "2026-12-22", or "2026-12-22T18:00Z" for a second file on one day. Text order is time order.
pub(crate) fn date(s: &str) -> bool {
    let like = |s: &str, form: &str| s.len() == form.len() && s.bytes().zip(form.bytes()).all(|(c, f)| if f == b'0' { c.is_ascii_digit() } else { c == f });
    like(s, "0000-00-00") || like(s, "0000-00-00T00:00Z")
}

/// A game's or a source's id. One this copy doesn't know is a newer one's.
pub(crate) fn id(s: &str) -> bool { (1..=60).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') }

pub(crate) fn hash(h: &str) -> bool { h.len() == 8 && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) }

/// A name people read, in any language: no slash, so no path and no link, and no line of an ini.
pub(crate) fn name(s: &str, max: usize) -> bool { s.trim() == s && s.chars().count() <= max && s.chars().all(|c| c.is_alphanumeric() || " '\u{2019}-_.:&,()[]!?·•★「」・･".contains(c)) }

pub(crate) trait Dated { fn updated(&self) -> &str; }

/// A file as it was read last, kept in the settings for the next start. `bundled`: the copy this version was built with. Its data holds
/// everything that copy says, so only a file with a later date counts.
pub(crate) struct Saved<T: 'static> { setting: &'static str, bundled: &'static str, parse: fn(&str) -> Result<T>, now: RwLock<Option<Arc<T>>> }

impl<T: Dated> Saved<T> {
    pub const fn new(setting: &'static str, bundled: &'static str, parse: fn(&str) -> Result<T>) -> Self { Saved { setting, bundled, parse, now: RwLock::new(None) } }

    /// A broken copy on disk leaves the built-in data.
    pub fn load(&self, db: &Db) {
        let read = db.setting(self.setting).ok().flatten().and_then(|t| (self.parse)(&t).ok());
        if let Ok(mut now) = self.now.write() { *now = read.map(Arc::new); }
    }

    /// Keep a file that came. True when gachamod knows something else now.
    pub fn save(&self, db: &Db, text: &str) -> Result<bool> {
        let file = (self.parse)(text)?;
        if db.setting(self.setting)?.as_deref() == Some(text) { return Ok(false); }
        db.set_setting(self.setting, text)?;
        let before = self.newer().is_some();
        if let Ok(mut now) = self.now.write() { *now = Some(Arc::new(file)); }
        Ok(before || self.newer().is_some())
    }

    pub fn bundled(&self) -> Option<T> { (self.parse)(self.bundled).ok() }

    /// The file read last, when it's newer than this version.
    pub fn newer(&self) -> Option<Arc<T>> {
        let now = self.now.read().ok()?.clone()?;
        let ours = self.bundled();
        (now.updated() > ours.as_ref().map_or("", |b| b.updated())).then_some(now)
    }

    #[cfg(test)]
    pub fn forget(&self) { *self.now.write().unwrap() = None; }
}

/// Tables made of the built-in data and what a file added, by game. Made when somebody asks, and again after `forget`. What was handed
/// out stays: it's kept for as long as the app runs.
pub(crate) struct Tables<T: 'static>(RwLock<BTreeMap<String, &'static T>>);

impl<T> Tables<T> {
    pub const fn new() -> Self { Tables(RwLock::new(BTreeMap::new())) }

    pub fn get(&self, game: &str, make: impl FnOnce() -> T) -> &'static T {
        if let Some(t) = self.0.read().unwrap_or_else(|e| e.into_inner()).get(game) { return t; }
        // made under the lock, so one from the data before never lands after a `forget`
        self.0.write().unwrap_or_else(|e| e.into_inner()).entry(game.into()).or_insert_with(|| Box::leak(Box::new(make())))
    }

    pub fn forget(&self) { self.0.write().unwrap_or_else(|e| e.into_inner()).clear(); }
}

#[cfg(test)]
pub(crate) mod tests;
