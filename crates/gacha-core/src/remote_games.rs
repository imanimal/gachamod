//! Remote game data: `curated/games.json`, read from GitHub at most once a day while Settings, Online lookups, "Game
//! data" is on. It fills in a game's GameBanana page and mod loader without a new release, so a game that comes out
//! before its modding tools (Petit Planet) can get them the day they exist. Owner: SYSTEM area.
//!
//! Only games in `REMOTE` take it, and only these fields: whether the game is listed at all (a game in
//! `games::waiting()` stays out of the app until `listed` is true), the GameBanana game id and character category, the
//! importer code, whether XXMI runs it, the importer package's GitHub repository (what `xxmi_setup` downloads) and a
//! link to a community loader. A file is checked field by field and anything that doesn't fit is left out. The copy built into
//! the app is used until a copy with a later `updated` is read, and the last copy read is kept for the next start.

use crate::db::Db;
use crate::error::{Error, Result};
use crate::games::{self, GameDef};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::RwLock;

/// On main, like the hand-picked mods (src/screens/browse/bannerPicks.ts). Copies up to 1.0.0-alpha.3 read the branch
/// animal/game-themes, so that branch has to stay while anyone runs one.
pub const URL: &str = "https://raw.githubusercontent.com/imanimal/gachamod/main/curated/games.json";
const BUNDLED: &str = include_str!("../../../curated/games.json");
const SETTING: &str = "games.remote";
/// Games the remote data may change.
pub const REMOTE: &[&str] = &["pp"];
/// A game data file is a few hundred bytes; anything this big isn't one.
const MAX_BYTES: usize = 64 * 1024;

/// What the remote data says about one game. Missing fields keep the built-in value.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct GameData {
    /// Show a game from `games::waiting()`. Built-in games are always listed.
    pub listed: Option<bool>,
    pub gamebanana_id: Option<u32>,
    pub gb_character_category: Option<u64>,
    /// An XXMI importer code ("PPMI") or "3DMigoto" for a community loader.
    pub importer: Option<String>,
    pub xxmi: Option<bool>,
    /// "owner/name" of the importer's package on GitHub, for installing it through XXMI's packages.
    pub package_repo: Option<String>,
    /// Where to get a community loader: a gamebanana.com or github.com page.
    pub loader_url: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct GameDataFile {
    /// A date or time ("2026-12-04" or "2026-12-04T18:00Z"); the later of the built-in and saved copies wins.
    pub updated: String,
    pub games: HashMap<String, GameData>,
}

struct Applied { file: GameDataFile, repos: HashMap<String, &'static str> }
static APPLIED: RwLock<Option<Applied>> = RwLock::new(None);

/// Read a game data file, keeping only what's allowed.
pub fn parse(text: &str) -> Result<GameDataFile> {
    if text.len() > MAX_BYTES { return Err(Error::Invalid("The game data file is too big".into())); }
    let f: GameDataFile = serde_json::from_str(text.trim_start_matches('\u{feff}'))?;
    let games = f.games.into_iter().filter(|(id, _)| REMOTE.contains(&id.as_str())).map(|(id, d)| (id, clean(d))).collect();
    Ok(GameDataFile { updated: f.updated.trim().to_string(), games })
}

fn clean(d: GameData) -> GameData {
    let importer = d.importer.map(|c| c.trim().to_string()).filter(|c| c == "3DMigoto" || importer_code(c));
    let community = importer.as_deref() == Some("3DMigoto");
    GameData {
        listed: d.listed,
        gamebanana_id: d.gamebanana_id.filter(|&id| id > 0),
        gb_character_category: d.gb_character_category.filter(|&id| id > 0),
        xxmi: d.xxmi.map(|x| x && !community),
        package_repo: d.package_repo.map(|r| r.trim().to_string()).filter(|r| github_repo(r)),
        loader_url: d.loader_url.map(|u| u.trim().to_string()).filter(|u| loader_link(u)),
        importer,
    }
}

/// "PPMI": 2 to 10 capital letters or digits, like XXMI's codes.
fn importer_code(c: &str) -> bool {
    (2..=10).contains(&c.len()) && c.chars().all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit())
}

/// "SpectrumQT/PPMI-Package".
fn github_repo(r: &str) -> bool {
    let part = |p: &str| (1..=100).contains(&p.len()) && p != "." && p != ".." && p.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    matches!(r.split('/').collect::<Vec<_>>()[..], [owner, name] if part(owner) && part(name))
}

/// A page on GameBanana or GitHub, nothing else.
fn loader_link(u: &str) -> bool {
    ["https://gamebanana.com/", "https://github.com/"].iter().any(|p| u.starts_with(p)) && u.len() <= 300
        && u.chars().all(|c| c.is_ascii_graphic() && c != '"' && c != '\\')
}

/// Use the built-in copy or the saved one, whichever is newer. Called once at start, before anything lists games.
pub fn load(db: &Db) -> bool {
    let bundled = parse(BUNDLED).unwrap_or_default();
    let saved = db.setting(SETTING).ok().flatten().and_then(|t| parse(&t).ok());
    apply(match saved { Some(s) if s.updated >= bundled.updated => s, _ => bundled })
}

/// Read the file from GitHub. Checks it parses before handing it back.
pub async fn fetch(http: &reqwest::Client) -> Result<String> {
    // the file is a few KB: nothing past this is read, and a stalled answer doesn't hang the check
    const MAX: usize = 1 << 20;
    let mut resp = http.get(URL).timeout(std::time::Duration::from_secs(20)).send().await?.error_for_status()?;
    let mut bytes = Vec::new();
    while let Some(chunk) = resp.chunk().await? {
        bytes.extend_from_slice(&chunk);
        if bytes.len() > MAX { return Err(Error::Decode("the game list is too big".into())); }
    }
    let text = String::from_utf8_lossy(&bytes).into_owned();
    parse(&text)?;
    Ok(text)
}

/// Keep a copy read by `fetch` and use it if it's the newest. True when the games changed.
pub fn save(db: &Db, text: &str) -> Result<bool> {
    parse(text)?;
    db.set_setting(SETTING, text)?;
    Ok(load(db))
}

/// Apply a file to the game table. True when it changed anything.
fn apply(file: GameDataFile) -> bool {
    if APPLIED.read().ok().is_some_and(|a| a.as_ref().is_some_and(|a| a.file == file)) { return false; }
    let (list, repos) = table(&file);
    let now = games::all();
    let changed = list.len() != now.len() || list.iter().zip(now).any(|(a, b)| {
        (a.id, a.gamebanana_id, a.gb_character_category, a.importer, a.xxmi) != (b.id, b.gamebanana_id, b.gb_character_category, b.importer, b.xxmi)
    });
    let loaders_changed = APPLIED.read().ok().map(|a| a.as_ref().map(|a| loaders(&a.file)) != Some(loaders(&file))).unwrap_or(true);
    games::set_live(Box::leak(list.into_boxed_slice()));
    if let Ok(mut a) = APPLIED.write() { *a = Some(Applied { file, repos }); }
    changed || loaders_changed
}

/// The game table a file makes: the built-in games plus the waiting ones it lists, each with its data applied, and the
/// package repositories it names by importer code.
fn table(file: &GameDataFile) -> (Vec<GameDef>, HashMap<String, &'static str>) {
    let leak = |s: &str| -> &'static str { Box::leak(s.to_string().into_boxed_str()) };
    let mut repos = HashMap::new();
    let listed = |g: &&GameDef| file.games.get(g.id).and_then(|d| d.listed) == Some(true);
    let list = games::built_in().iter().chain(games::waiting().iter().filter(listed)).map(|g| {
        let mut g = g.clone();
        let Some(d) = file.games.get(g.id) else { return g };
        if let Some(id) = d.gamebanana_id { g.gamebanana_id = id; }
        if let Some(c) = d.gb_character_category { g.gb_character_category = Some(c); }
        if let Some(code) = &d.importer { g.importer = leak(code); }
        g.xxmi = g.importer != "3DMigoto" && d.xxmi.unwrap_or(g.xxmi);
        if let Some(r) = &d.package_repo { repos.insert(g.importer.to_ascii_uppercase(), leak(r)); }
        g
    }).collect();
    (list, repos)
}

fn loaders(f: &GameDataFile) -> Vec<(String, Option<String>)> {
    let mut v: Vec<_> = f.games.iter().map(|(id, d)| (id.clone(), d.loader_url.clone())).collect();
    v.sort();
    v
}

/// The package repository the remote data gives an importer code, for codes `xxmi_setup` doesn't know.
pub fn package_repo(code: &str) -> Option<&'static str> {
    APPLIED.read().ok()?.as_ref()?.repos.get(&code.to_ascii_uppercase()).copied()
}

/// The community loader link the remote data gives a game.
pub fn loader_url(id: &str) -> Option<String> {
    APPLIED.read().ok()?.as_ref()?.file.games.get(id)?.loader_url.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_copy_parses() {
        let f = parse(BUNDLED).unwrap();
        assert!(!f.updated.is_empty());
        assert!(f.games.contains_key("pp"));
    }

    #[test]
    fn only_listed_games_and_valid_fields_are_kept() {
        let f = parse(r#"{"updated":"2026-12-04","games":{
            "gi":{"gamebananaId":1},
            "pp":{"gamebananaId":12345,"importer":"PPMI","xxmi":true,"packageRepo":"SpectrumQT/PPMI-Package",
                  "loaderUrl":"https://gamebanana.com/tools/1"}}}"#).unwrap();
        assert!(!f.games.contains_key("gi"));
        let pp = &f.games["pp"];
        assert_eq!((pp.gamebanana_id, pp.importer.as_deref(), pp.xxmi), (Some(12345), Some("PPMI"), Some(true)));
        assert_eq!(pp.package_repo.as_deref(), Some("SpectrumQT/PPMI-Package"));

        let bad = parse(r#"{"games":{"pp":{"gamebananaId":0,"importer":"ppmi; rm","packageRepo":"../x/y",
            "loaderUrl":"https://evil.example/loader.exe"}}}"#).unwrap();
        assert_eq!(bad.games["pp"], GameData::default());

        let community = parse(r#"{"games":{"pp":{"importer":"3DMigoto","xxmi":true}}}"#).unwrap();
        assert_eq!(community.games["pp"].xxmi, Some(false));
    }

    #[test]
    fn waiting_games_show_only_when_listed() {
        let has_pp = |text: &str| table(&parse(text).unwrap()).0.iter().any(|g| g.id == "pp");
        assert!(!has_pp(BUNDLED));
        assert!(!has_pp(r#"{"games":{"pp":{"gamebananaId":12345}}}"#));
        assert!(!has_pp(r#"{"games":{"pp":{"listed":false}}}"#));
        assert!(has_pp(r#"{"games":{"pp":{"listed":true}}}"#));
        assert!(!games::built_in().iter().any(|g| g.id == "pp"));
    }

    #[test]
    fn repos_and_links_are_checked() {
        assert!(github_repo("leotorrez/ZZMI-Package"));
        assert!(!github_repo("a/b/c") && !github_repo("../x") && !github_repo("a/..") && !github_repo("a b/c"));
        assert!(loader_link("https://github.com/someone/loader/releases"));
        assert!(!loader_link("http://gamebanana.com/x") && !loader_link("https://gamebanana.com.evil/x"));
        assert!(importer_code("PPMI") && importer_code("HYGMI") && !importer_code("P") && !importer_code("ppmi"));
    }
}
