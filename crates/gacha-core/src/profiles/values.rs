//! Whose a toggle is when profiles switch while the game runs. The game only reads saved option values as it loads, so the
//! values of the profile switched to wait until it closes (`pending_key`), and it goes on with the ones it has. It also
//! saves a toggle only seconds after the key. So a switch remembers what the file had, and the profiles in use since then
//! (`Switch`).
//!
//! - The game's first save after a switch has toggles from all of them. One goes to the profile that was in use when
//!   gachamod pressed its key (the menu over the game), unless the player could have toggled it in a later one, else to the
//!   only one of them that has the mod on. A toggle by the player's own key on a mod that two of them have on could be
//!   either's, and goes to none.
//! - What changes after that save is set in the profile in use, and wins over its value that waits.
//! - Once the game is closed there is nothing left to tell apart (`closed`).
//! - Options the game itself keeps for each profile (live/options.rs) are none of this: the file says whose each value is.

use super::*;
use std::collections::{BTreeMap, HashSet};

type Values = BTreeMap<String, Vec<VarValue>>;

#[derive(Default, Serialize, Deserialize)]
struct Switch {
    /// The profiles in use since the file had `base`, each with when it came (ms). The last one is in use now.
    used: Vec<(i64, u64)>,
    /// The game saved since the last switch: `base` has what it saved then.
    settled: bool,
    /// Toggles gachamod pressed since `base`, with when.
    pressed: Vec<(String, u64)>,
    /// Mods that went on or off in one of them meanwhile, with when last: before that they may have been on there.
    #[serde(default)]
    moved: Vec<(String, u64)>,
    base: Values,
}

/// In `Switch::used`, a time nobody can say anything about: before an older version of a profile was put back.
const UNKNOWN: i64 = 0;

fn key(game: &str) -> String { format!("{game}.profileSwitch") }
fn read(db: &Db, game: &str) -> Option<Switch> { db.setting_json(&key(game)).ok().flatten().filter(|s: &Switch| !s.used.is_empty()) }

// When gachamod last pressed a toggle of each mod (ms).
crate::live::shared_list!(presses, (String, String, u64));

/// A toggle of this mod was pressed from the menu over the game.
pub(crate) fn note_press(game: &str, mod_id: &str) {
    let now = millis(std::time::SystemTime::now());
    presses(|l| { l.retain(|(g, m, _)| g != game || m != mod_id); l.push((game.into(), mod_id.into(), now)); });
}

fn pressed_since(game: &str, at: u64) -> Vec<(String, u64)> { presses(|l| l.iter().filter(|(g, _, t)| g == game && *t > at).map(|p| (p.1.clone(), p.2)).collect()) }

fn millis(t: std::time::SystemTime) -> u64 { t.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) }

/// The values the file has for each mod, and when it was written. None when it can't be read now. A mod that was turned
/// off by renaming its folder is still in the running game under the name it had.
fn in_file(db: &Db, game: &str) -> Option<(Values, u64)> {
    let imp = games::importer_dir(db, game).ok()?;
    let at = std::fs::metadata(imp.join("d3dx_user.ini")).ok().filter(|m| m.is_file())?.modified().ok().map(millis)?;
    let lines = ini::read_user_vars(&imp).ok()?;
    let on_name = |rel: &str| rel.split('/').map(library::display_folder).collect::<Vec<_>>().join("/");
    let values = library::list(db, game).ok()?.into_iter().map(|m| (m.id, ini::user_vars_in(&lines, &imp, &on_name(&m.rel_path)))).filter(|(_, v)| !v.is_empty()).collect();
    Some((values, at))
}

pub(super) fn same_var(a: &VarValue, b: &VarValue) -> bool { a.ini.eq_ignore_ascii_case(&b.ini) && a.var.eq_ignore_ascii_case(&b.var) }

/// The values that are other than they were.
fn changed(was: Option<&Vec<VarValue>>, now: &[VarValue]) -> Vec<VarValue> {
    now.iter().filter(|n| was.and_then(|w| w.iter().find(|w| same_var(w, n))).is_none_or(|w| ini::norm_value(&w.value) != ini::norm_value(&n.value))).cloned().collect()
}

/// `over` on top of `vals`.
pub(super) fn with(mut vals: Vec<VarValue>, over: Vec<VarValue>) -> Vec<VarValue> {
    for o in over {
        match vals.iter_mut().find(|v| same_var(v, &o)) { Some(v) => v.value = o.value, None => vals.push(o) }
    }
    vals
}

/// The game runs and profile `to` took the place of `from`.
pub(super) fn switched(db: &Db, game: &str, from: Option<i64>, to: i64) -> Result<()> {
    let now = millis(std::time::SystemTime::now());
    let mut s = match read(db, game).filter(|s| !s.settled) {
        // switched again without a save in between: the next save has all of them
        Some(s) => s,
        None => {
            // without a file to compare with, what it has next says nothing
            let Some((base, at)) = in_file(db, game).or_else(|| Some((Values::new(), 0)).filter(|_| no_file(db, game))) else { done(db, game); return Ok(()) };
            Switch { used: vec![(from.unwrap_or(UNKNOWN), at)], base, ..Default::default() }
        }
    };
    let since = s.used[0].1;
    s.pressed.retain(|(m, _)| !pressed_since(game, since).iter().any(|p| p.0 == *m));
    s.pressed.extend(pressed_since(game, since));
    s.used.push((to, now));
    db.set_setting_json(&key(game), &s)
}

fn no_file(db: &Db, game: &str) -> bool { games::importer_dir(db, game).is_ok_and(|i| !i.join("d3dx_user.ini").exists()) }

/// The profile in use got the values of an older version while the game runs: they win over what was toggled before.
pub(super) fn put_back(db: &Db, game: &str, id: i64) -> Result<()> {
    // toggled before that, or after: only gachamod's own presses say which
    match read(db, game) {
        Some(mut s) if !s.settled => { s.used.push((UNKNOWN, millis(std::time::SystemTime::now()))); db.set_setting_json(&key(game), &s)?; }
        _ => done(db, game),
    }
    switched(db, game, None, id)
}

/// These mods went on or off in the profile in use.
pub(super) fn list_changed<'a>(db: &Db, game: &str, ids: impl Iterator<Item = &'a String>) {
    let Some(mut s) = read(db, game).filter(|s| !s.settled) else { return };
    let now = millis(std::time::SystemTime::now());
    let ids: Vec<&String> = ids.collect();
    if ids.is_empty() { return; }
    s.moved.retain(|m| !ids.contains(&&m.0));
    s.moved.extend(ids.into_iter().map(|id| (id.clone(), now)));
    let _ = db.set_setting_json(&key(game), &s);
}

/// Nothing is left to sort out.
pub(super) fn done(db: &Db, game: &str) { let _ = db.clear_setting(&key(game)); }

/// The game is closed: its last save is looked at once, and the next run starts from scratch.
pub(super) fn closed(db: &Db, game: &str) { look(db, game); done(db, game); }

/// The game may have saved: the first save after a switch says what was toggled before it.
pub(crate) fn look(db: &Db, game: &str) {
    crate::live::options::read(db, game);
    let Some(mut s) = read(db, game).filter(|s| !s.settled) else { return };
    let last = s.used.last().map_or(0, |u| u.1);
    let Some((mut now, _)) = in_file(db, game).filter(|(_, at)| *at > last) else { return };
    let by_game = crate::live::options::kept_in_game(db, game);
    for all in [&mut now, &mut s.base] { for (id, l) in all.iter_mut() { l.retain(|v| !by_game.contains(&(id.clone(), v.ini.to_lowercase(), v.var.to_lowercase()))); } }
    let since = s.used[0].1;
    for p in pressed_since(game, since) { s.pressed.retain(|(m, _)| *m != p.0); s.pressed.push(p); }
    // what each of them has on. One that is gone, or a time nobody knows, could have had anything on
    let lists: BTreeMap<i64, HashSet<String>> = s.used.iter().filter_map(|(p, _)| Some((*p, get(db, *p).and_then(|_| members(db, *p)).ok()?.into_iter().collect()))).collect();
    for (id, vals) in &now {
        let news = changed(s.base.get(id), vals);
        if news.is_empty() { continue; }
        // the ones it can be from: those that may have had the mod on, since a time
        let can = |p: i64, since: u64| s.moved.iter().any(|m| m.0 == *id && m.1 > since) || lists.get(&p).is_none_or(|l| l.contains(id));
        let whose = match s.pressed.iter().find(|p| p.0 == *id).and_then(|(_, at)| Some((*at, s.used.iter().rposition(|u| u.1 <= *at)?))) {
            Some((at, i)) => Some(s.used[i].0).filter(|p| s.used[i..].iter().all(|u| u.0 == *p || !can(u.0, at))),
            None => {
                let first = s.used.iter().map(|u| u.0).find(|p| can(*p, 0));
                first.filter(|p| s.used.iter().all(|u| u.0 == *p || !can(u.0, 0)))
            }
        };
        if let Some(p) = whose.filter(|p| lists.contains_key(p)) { let _ = put(db, p, id, &news); }
    }
    let to = s.used.last().copied().into_iter().collect();
    let _ = db.set_setting_json(&key(game), &Switch { used: to, settled: true, base: now, ..Default::default() });
}

pub(super) fn put(db: &Db, profile: i64, mod_id: &str, vals: &[VarValue]) -> Result<()> {
    let tx = db.conn.unchecked_transaction()?;
    for v in vals {
        // the same value, however the game wrote its name
        tx.execute("DELETE FROM profile_vars WHERE profile_id = ?1 AND mod_id = ?2 AND lower(ini) = lower(?3) AND lower(var) = lower(?4)", params![profile, mod_id, v.ini, v.var])?;
        tx.execute("INSERT INTO profile_vars (profile_id, mod_id, ini, var, value) VALUES (?1, ?2, ?3, ?4, ?5)", params![profile, mod_id, v.ini, v.var, v.value])?;
    }
    tx.commit()?;
    Ok(())
}

/// Options that `from` has a value for and `to` never had one for (nobody had touched them while it was in use) are what the mod starts
/// with in `to`. Else it would go on with the ones of `from`.
pub(super) fn first_time(db: &Db, game: &str, from: i64, to: i64) -> Result<()> {
    let has = profile_vars(db, to)?;
    for (id, vals) in profile_vars(db, from)? {
        let new: Vec<VarValue> = vals.into_iter().filter(|v| !has.get(&id).is_some_and(|h| h.iter().any(|h| same_var(h, v)))).collect();
        if new.is_empty() { continue; }
        let Ok(m) = library::get(db, game, &id) else { continue };
        let starts = ini::starts_of(std::path::Path::new(&m.path));
        let own: Vec<VarValue> = new.into_iter().filter_map(|v| Some(VarValue { value: starts.get(&(v.ini.to_lowercase(), v.var.to_lowercase()))?.clone(), ..v })).collect();
        put(db, to, &id, &own)?;
    }
    Ok(())
}

/// The waiting values of the profile in use, with what was set since in the game (its saves) on top.
pub(super) fn with_news(db: &Db, id: i64, game: &str) -> Result<HashMap<String, Vec<VarValue>>> {
    // it may put values into this profile, so before its values are read
    look(db, game);
    let mut own = profile_vars(db, id)?;
    let Some(s) = read(db, game).filter(|s| s.settled && s.used.last().is_some_and(|u| u.0 == id)) else { return Ok(own) };
    for (m, now) in in_file(db, game).map(|f| f.0).unwrap_or_default() {
        let news = changed(s.base.get(&m), &now);
        // a mod the profile has no values for takes the file's anyway (`saved_vars_of`)
        if let Some(v) = own.remove(&m) { own.insert(m, with(v, news)); }
    }
    Ok(own)
}

/// The waiting values as they are to be written now, saved in the profile too.
pub(super) fn settle(db: &Db, id: i64, game: &str) -> Result<()> {
    for (m, vals) in with_news(db, id, game)? { put(db, id, &m, &vals)?; }
    Ok(())
}
