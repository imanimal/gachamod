//! What an extension may change in the library, one ability each (`permissions.manage`, `ABILITIES`): turn mods on and
//! off, set a mod's options, switch to a profile or make one, queue a download from a GameBanana page. Every call goes
//! through the function the app itself uses, so its own rules hold (one skin per character, live switching, options only
//! while the game is closed).
//!
//! The window checks a call first (screens/extensions/gate.ts: a click or a key press in a page on screen). Here it is
//! checked again against the package on disk and what the player said yes to: the ability, the game, that every id is in
//! that game's library, how many at once and how often. Nothing the page says about itself counts.
//! Owner: EXTENSIONS area.

use super::{active, bad, taken_away, Manifest};
use crate::db::Db;
use crate::error::{Error, Result};
use crate::ini::{self, VarInfo, VarValue};
use crate::model::{ModChange, Profile};
use crate::profiles::{self, SwitchReport};
use crate::queue::QueueRequest;
use crate::library;
use serde::Serialize;
use std::collections::{BTreeMap, VecDeque};
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Mods one call can turn on or off.
pub const MAX_MODS: usize = 50;
/// Changes one extension can make in `WINDOW`.
const MAX_CHANGES: usize = 5;
const WINDOW: Duration = Duration::from_secs(1);

/// Whether a package has an ability now, for this game.
pub fn may(m: &Manifest, ability: &str, game: &str) -> Result<()> {
    if m.taken.iter().any(|k| k.strip_prefix("manage:") == Some(ability)) { return Err(taken_away(m)); }
    if !m.permissions.manage.iter().any(|a| a == ability) { return Err(bad(format!("{} doesn't ask for \"{ability}\" in permissions.manage", m.name))); }
    for_game(m, game)
}

fn for_game(m: &Manifest, game: &str) -> Result<()> {
    if !m.games.is_empty() && !m.games.iter().any(|g| g == game) { return Err(bad(format!("{} isn't for this game", m.name))); }
    Ok(())
}

/// When each extension changed something lately.
#[derive(Default)]
pub struct Pace(BTreeMap<String, VecDeque<Instant>>);

impl Pace {
    /// Count a change by `id` at `now`, or refuse it when there were too many just before.
    pub fn take(&mut self, id: &str, now: Instant) -> Result<()> {
        let lately = self.0.entry(id.to_string()).or_default();
        while lately.front().is_some_and(|t| now.duration_since(*t) >= WINDOW) { lately.pop_front(); }
        if lately.len() >= MAX_CHANGES { return Err(Error::Conflict("Too many changes at once. Wait a second, then try again".into())); }
        lately.push_back(now);
        Ok(())
    }
}

static PACE: Mutex<Option<Pace>> = Mutex::new(None);

/// The checks before every change: the ability, how often, and that gachamod isn't moving mod files (`busy`).
fn begin(db: &Db, data_dir: &Path, id: &str, ability: &str, game: &str, busy: bool) -> Result<Manifest> {
    let (m, _) = active(db, data_dir, id)?;
    may(&m, ability, game)?;
    if busy { return Err(Error::Conflict("gachamod is moving mod files right now. Try again when it's done".into())); }
    PACE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Pace::default).take(id, Instant::now())?;
    Ok(m)
}

/// The ids once each: at least one, at most `MAX_MODS`, all in this game's library.
fn mine(db: &Db, game: &str, ids: &[String]) -> Result<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for i in ids { if !out.contains(i) { out.push(i.clone()); } if out.len() > MAX_MODS { return Err(bad(format!("{MAX_MODS} mods at a time is the most"))); } }
    if out.is_empty() { return Err(bad("Name at least one mod")); }
    let have = library::list(db, game)?;
    match out.iter().find(|i| !have.iter().any(|m| &m.id == *i)) {
        Some(i) => Err(bad(format!("There's no mod \"{}\" in this game's library", clip(i)))),
        None => Ok(out),
    }
}

/// An id or a value from a page, short enough for a message.
fn clip(s: &str) -> String { s.chars().filter(|c| !c.is_control()).take(40).collect() }

pub fn set_mods(db: &Db, data_dir: &Path, id: &str, game: &str, ids: &[String], on: bool, busy: bool) -> Result<ModChange> {
    begin(db, data_dir, id, "mods", game, busy)?;
    library::set_enabled_with(db, game, &mine(db, game, ids)?, on, None)
}

/// One of a mod's options for a page.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModOption {
    /// What `set_option` takes: the ini and the variable.
    pub id: String,
    pub label: String,
    /// "switch" (0 and 1) or "list".
    pub kind: String,
    pub value: Option<String>,
    pub values: Vec<String>,
    /// Names for some values, when the mod says what they are.
    pub names: BTreeMap<String, String>,
}

fn option_id(v: &VarInfo) -> String { format!("{}:{}", v.ini, v.var) }

/// The options a mod saves (its toggles that stay as they are after a restart).
pub fn options(db: &Db, data_dir: &Path, id: &str, game: &str, mod_id: &str) -> Result<Vec<ModOption>> {
    let (m, _) = active(db, data_dir, id)?;
    may(&m, "options", game)?;
    mine(db, game, &[mod_id.to_string()])?;
    Ok(ini::inspect(db, game, mod_id)?.vars.into_iter().filter(|v| v.persist).map(|v| ModOption {
        id: option_id(&v), value: v.current.or(v.default), label: v.label, kind: v.kind, values: v.values, names: v.names,
    }).collect())
}

/// What an option was and is now, for Undo and Redo (`ini::set_var`), and its label.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OptionChange { pub id: String, pub was: VarValue, pub now: VarValue, pub label: String }

/// Set some options of one mod, by the ids `options` gives: all of them or, when one doesn't fit, none.
#[allow(clippy::too_many_arguments)]
pub fn set_options(db: &Db, data_dir: &Path, id: &str, game: &str, mod_id: &str, values: &BTreeMap<String, String>, busy: bool) -> Result<Vec<OptionChange>> {
    begin(db, data_dir, id, "options", game, busy)?;
    mine(db, game, &[mod_id.to_string()])?;
    if values.is_empty() { return Err(bad("Name at least one option")); }
    let vars = ini::inspect(db, game, mod_id)?.vars;
    let changes = values.iter().map(|(option, value)| {
        let v = vars.iter().find(|v| v.persist && &option_id(v) == option).ok_or_else(|| bad(format!("That mod has no option \"{}\"", clip(option))))?;
        let fits = if v.values.is_empty() { value.len() <= 16 && value.parse::<f64>().is_ok_and(f64::is_finite) } else { v.values.iter().any(|x| x == value) };
        if !fits {
            return Err(bad(if v.values.is_empty() { format!("\"{}\" isn't a number", clip(value)) } else { format!("\"{}\" isn't one of {}", clip(value), v.values.join(", ")) }));
        }
        let at = |value: String| VarValue { ini: v.ini.clone(), var: v.var.clone(), value };
        let was = v.current.clone().or(v.default.clone()).or(v.values.first().cloned()).unwrap_or_else(|| "0".into());
        Ok(OptionChange { id: option.clone(), was: at(was), now: at(value.clone()), label: v.label.clone() })
    }).collect::<Result<Vec<_>>>()?;
    for (i, c) in changes.iter().enumerate() {
        if let Err(e) = ini::set_var(db, game, mod_id, &c.now) {
            for done in &changes[..i] { let _ = ini::set_var(db, game, mod_id, &done.was); }
            return Err(e);
        }
    }
    Ok(changes)
}

/// A game's profiles for a page.
pub fn profiles(db: &Db, data_dir: &Path, id: &str, game: &str) -> Result<Vec<Profile>> {
    let (m, _) = active(db, data_dir, id)?;
    may(&m, "profiles", game)?;
    profiles::list(db, game)
}

pub fn use_profile(db: &Db, data_dir: &Path, id: &str, game: &str, profile: i64, busy: bool) -> Result<SwitchReport> {
    begin(db, data_dir, id, "profiles", game, busy)?;
    if !profiles::list(db, game)?.iter().any(|p| p.id == profile) { return Err(bad("There's no such profile for this game")); }
    profiles::activate(db, profile)
}

/// A profile from the mods as they are now, which becomes the one in use, as New profile does.
pub fn save_profile(db: &Db, data_dir: &Path, id: &str, game: &str, name: &str, busy: bool) -> Result<SwitchReport> {
    begin(db, data_dir, id, "profiles", game, busy)?;
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 60 || name.chars().any(char::is_control) { return Err(bad("A profile needs a name of up to 60 characters")); }
    let made = profiles::create(db, game, name, None)?;
    profiles::activate(db, made.id)
}

/// The download an extension asked for and the player said yes to, as it may go in the queue: one file of a GameBanana
/// page. The address is made here from the file's id, whatever the request says.
pub fn download(db: &Db, data_dir: &Path, id: &str, game: &str, mut req: QueueRequest) -> Result<QueueRequest> {
    begin(db, data_dir, id, "install", game, false)?;
    if req.game != game { return Err(bad("That mod is for another game")); }
    if req.gb_mod_id == 0 || req.file_id == 0 || req.local_path.is_some() { return Err(bad("Extensions add mods only from a GameBanana page and one of the page's files")); }
    req.url = format!("https://gamebanana.com/dl/{}", req.file_id);
    req.alternates.clear();
    req.then.clear();
    req.meta.replaces = None;
    Ok(req)
}
