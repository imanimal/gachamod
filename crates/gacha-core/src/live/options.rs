//! Each profile keeps its own options of a mod (what its toggles are set to) while the game runs. The loader has them in memory and
//! writes them over d3dx_user.ini, so a switch can't bring them through that file. live.ini has a variable of its own for each profile
//! and option (`$o3x1a2b3c4d`): in the frame `$prof` says another profile is in use, the game puts away the options of the one before
//! and takes this one's. All of it is saved with the rest, so the file says what every profile has (`read`), toggles of the last second
//! included.
//!
//! That goes for every mod some profile has on, and there is room for the next profiles the player makes: the game loads live.ini once,
//! and a profile made while it runs has to work too. `$u3`: profile 3 has values of its own there. One that hasn't goes on with what is
//! set. With very many options only those that profiles share are in (`shared`).
//!
//! An expression can't name an option by its path when that has a space, so each of the mods' inis gets a small file in gachamod's folder
//! with the same namespace, where the short name does (`files`).
//!
//! `$ostamp`: what gachamod itself changed (values written while the game was closed, an older version put back, options for a mod the
//! game hasn't read) counts at the next load, once, under a new stamp. Until the game has that stamp, the file says nothing about
//! profiles. Owner: INGAME area.

use super::*;
use crate::ini::{self, VarValue};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

/// As many values as live.ini gets at most, all profiles together.
const MOST: usize = 6000;
/// A loader's variable is a float, which has whole numbers up to here.
const STAMPS: u32 = 1 << 24;
const FILE: &str = "options-";
/// Profiles to come that a running game has room for.
const SPARE: i64 = 2;

/// A value the game takes at its next load. `kept`: one of a mod that was turned on again (the library's `mod_vars`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Once { pub mod_id: String, pub name: String, pub value: String, #[serde(default)] pub kept: bool }

/// What the running game can switch by itself: live.ini's stamp and its variables ("3x1a2b3c4d") as it read them.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Loaded { stamp: u32, names: HashSet<String>, spare: Vec<i64> }

/// `of`: the profiles with its value in each, and whether that one is saved as the profile's own. `on`: those that have the mod on.
struct Opt { mod_id: String, at: VarValue, ns: String, id: String, of: Vec<(i64, String, bool)>, on: Vec<i64> }

/// What live.ini says about options.
#[derive(Default)]
pub(super) struct Plan { opts: Arc<Vec<Opt>>, once: Vec<Once>, stamp: u32, own: i64, swaps: bool, spare: Vec<i64> }

type Declared = Arc<Vec<(VarValue, String)>>;
shared_list!(declared, (PathBuf, u64, Instant, Declared));
/// An ini that was looked at this long ago isn't looked at again: one switch asks for the list several times.
fn looked() -> Duration { Duration::from_secs(if cfg!(test) && std::env::var_os("GACHAMOD_REAL").is_none() { 0 } else { 4 }) }

/// The last list (`shared`), with what it was made of (`made_of`) and when.
type Made = ((String, String, u64, Option<SystemTime>), Instant, Arc<Vec<Opt>>);
thread_local! { static WRITTEN: std::cell::Cell<u64> = const { std::cell::Cell::new(0) }; }
thread_local! { static MADE: std::cell::RefCell<Option<Made>> = const { std::cell::RefCell::new(None) }; }

/// The options in a mod's inis, read again only when one of them changed.
fn options_of(imp: &Path, m: &ModEntry) -> Declared {
    let dir = PathBuf::from(&m.path);
    if let Some(d) = declared(|l| l.iter().find(|e| e.0 == dir && e.2.elapsed() < looked()).map(|e| e.3.clone())) { return d; }
    let stamp = ini::inis_stamp(&dir);
    if let Some(d) = declared(|l| l.iter_mut().find(|e| e.0 == dir && e.1 == stamp).map(|e| { e.2 = Instant::now(); e.3.clone() })) { return d; }
    let new: Declared = Arc::new(ini::kept_options(imp, &m.rel_path, &dir));
    declared(|l| { l.retain(|e| e.0 != dir); if l.len() >= 512 { l.remove(0); } l.push((dir, stamp, Instant::now(), new.clone())); });
    new
}

/// Those and the ones only the loader's file shows: it writes nothing it doesn't know.
fn known(imp: &Path, m: &ModEntry, now: &HashMap<String, String>, vals: &[VarValue]) -> Vec<(VarValue, String)> {
    let mut out: Vec<(VarValue, String)> = options_of(imp, m).to_vec();
    let mut there: HashSet<(String, String)> = out.iter().map(|(at, _)| place(at)).collect();
    for v in vals {
        if !there.insert(place(v)) { continue; }
        let ns = ini::option_space(imp, &m.rel_path, &v.ini);
        if let Some(value) = now.get(&full(&ns, &v.var)) { out.push((VarValue { value: value.clone(), ..v.clone() }, ns)); }
    }
    out
}

/// The stamp of what gachamod has now. A library that never needed one has 1, so a game's first load takes it like any other.
fn stamp_of(store: &Store) -> u32 { store.ostamp.max(1) }

fn full(ns: &str, var: &str) -> String { format!("{ns}\\{}", var.to_lowercase()) }
/// FNV-1a: the same option has the same variable in every live.ini, whatever else is listed.
fn short(name: &str) -> String { format!("{:08x}", name.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193))) }
fn number(v: &str) -> Option<String> { let v = ini::norm_value(v); v.parse::<f32>().is_ok_and(f32::is_finite).then_some(v) }
fn stamp_in(saved: &HashMap<String, String>) -> u32 { value_in(saved, "gachamod\\live\\ostamp").max(0) as u32 }
fn value_in(saved: &HashMap<String, String>, name: &str) -> i64 { saved.get(name).and_then(|v| v.parse::<f64>().ok()).map_or(0, |v| v.round() as i64) }
fn saved(imp: &Path) -> HashMap<String, String> { ini::user_values(imp, "").into_iter().collect() }

/// The options of every mod that one of these profiles has on, with each profile's value: its own, else what the game saved last. When that
/// is too much for live.ini, only of mods that two or more have on, for those.
fn shared(db: &Db, game: &str, profiles: &[ProfileLine]) -> Arc<Vec<Opt>> {
    if profiles.len() < 2 { return Default::default(); }
    let Ok(imp) = crate::games::importer_dir(db, game) else { return Default::default() };
    // the rows of the profiles (one that changes is written anew, or goes on or off), the mods that are loaded, and what the game saved
    let rows: String = db.conn.query_row("SELECT (SELECT count(*) || ' ' || coalesce(sum(rowid), 0) FROM profile_vars) || ' ' || (SELECT count(*) || ' ' || coalesce(sum(rowid * (enabled + 1)), 0) FROM profile_mods) \
        || ' ' || (SELECT count(*) || ' ' || coalesce(sum(id), 0) FROM profiles)", [], |r| r.get(0)).unwrap_or_default();
    let loaded = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for m in crate::library::list(db, game).unwrap_or_default().iter().filter(|m| m.loaded()) { (&m.id, &m.rel_path).hash(&mut h); }
        h.finish()
    };
    let of = (game.to_string(), rows, loaded, std::fs::metadata(imp.join("d3dx_user.ini")).and_then(|m| m.modified()).ok());
    if let Some(list) = MADE.with(|m| m.borrow().as_ref().filter(|m| m.0 == of && !m.0.1.is_empty() && m.1.elapsed() < looked()).map(|m| m.2.clone())) { return list; }
    let list = Arc::new(make(db, game, &imp, profiles));
    MADE.with(|m| *m.borrow_mut() = Some((of, Instant::now(), list.clone())));
    list
}

fn make(db: &Db, game: &str, imp: &Path, profiles: &[ProfileLine]) -> Vec<Opt> {
    let on: Vec<(i64, HashSet<String>)> = profiles.iter().filter(|p| p.id > 0 && p.id < 1 << BITS).map(|p| (p.id, profile_on(db, p.id))).collect();
    let mut mods: Vec<ModEntry> = crate::library::list(db, game).unwrap_or_default().into_iter()
        .filter(|m| m.loaded() && on.iter().any(|(_, l)| l.contains(&m.id))).collect();
    if mods.is_empty() { return Vec::new(); }
    // a mod inside another one has its own options, so the inner one names them
    mods.sort_by_key(|m| std::cmp::Reverse(m.rel_path.len()));
    let (now, vals) = (saved(imp), on.iter().map(|(p, _)| (*p, crate::profiles::options(db, *p))).collect::<HashMap<_, _>>());
    let (mut seen, mut ids, mut out) = (HashSet::new(), HashSet::new(), Vec::new());
    for m in &mods {
        let saved_in_one: Vec<VarValue> = vals.values().filter_map(|v| v.get(&m.id)).flatten().cloned().collect();
        let has: Vec<i64> = on.iter().filter(|(_, l)| l.contains(&m.id)).map(|x| x.0).collect();
        let own: HashMap<i64, HashMap<(String, String), &str>> = vals.iter().filter_map(|(p, v)| Some((*p, v.get(&m.id)?.iter().map(|v| (place(v), v.value.as_str())).collect()))).collect();
        for (at, ns) in &known(imp, m, &now, &saved_in_one) {
            let name = full(ns, &at.var);
            let id = short(&name);
            if !seen.insert(name.clone()) || !ids.insert(id.clone()) { continue; }
            let at_place = place(at);
            let of: Vec<(i64, String, bool)> = on.iter().filter_map(|(p, _)| {
                let own = own.get(p).and_then(|v| v.get(&at_place)).copied();
                Some((*p, number(own.or(now.get(&name).map(String::as_str)).unwrap_or(&at.value))?, own.is_some()))
            }).collect();
            out.push(Opt { mod_id: m.id.clone(), at: at.clone(), ns: ns.clone(), id, of, on: has.clone() });
        }
    }
    if out.len() * (on.len() + SPARE as usize) > MOST {
        out.retain_mut(|o| { let on = &o.on; o.of.retain(|x| on.contains(&x.0)); o.on.len() > 1 });
        let mut n = 0;
        out.retain(|o| { n += o.of.len(); n <= MOST });
    }
    out
}

/// The numbers of the next profiles, as long as there is room for them.
fn spare(db: &Db, opts: &[Opt], profiles: &[ProfileLine]) -> Vec<i64> {
    if opts.is_empty() || opts.iter().any(|o| o.of.len() < profiles.len()) { return Vec::new(); }
    let last: i64 = db.conn.query_row("SELECT seq FROM sqlite_sequence WHERE name = 'profiles'", [], |r| r.get(0)).unwrap_or(0);
    (last + 1..=last + SPARE).filter(|p| *p < 1 << BITS).collect()
}

fn place(v: &VarValue) -> (String, String) { (v.ini.to_lowercase(), v.var.to_lowercase()) }
fn values_match(a: &VarValue, b: &VarValue) -> bool { a.ini.eq_ignore_ascii_case(&b.ini) && a.var.eq_ignore_ascii_case(&b.var) }

#[cfg(test)]
thread_local! { pub(super) static SWAPS: std::cell::Cell<bool> = const { std::cell::Cell::new(true) }; }

pub(super) fn plan(db: &Db, game: &str, store: &Store, profiles: &[ProfileLine]) -> Plan {
    let swaps = profiles.len() > 1;
    #[cfg(test)]
    let swaps = swaps && SWAPS.with(|s| s.get());
    let opts = if swaps { shared(db, game, profiles) } else { Default::default() };
    Plan { spare: spare(db, &opts, profiles), opts, once: store.once.clone(), stamp: stamp_of(store), own: profile_in_use(db, game), swaps }
}

impl Plan {
    /// The game keeps an option for each profile. It knows the one in use by `$prof`.
    pub fn swaps(&self) -> bool { self.swaps }

    /// `prof`: nothing else in this live.ini has `$prof`.
    pub fn constants(&self, prof: bool) -> String {
        let mut s = String::from("global persist $ostamp = 0\r\nglobal persist $own = 0\r\n");
        if prof && self.swaps { s.push_str(&format!("global $prof = {}\r\n", self.own)); }
        for p in self.who() { s.push_str(&format!("global persist $u{p} = 0\r\n")); }
        for o in self.opts.iter() {
            for (p, v, _) in &o.of { s.push_str(&format!("global persist $o{p}x{} = {v}\r\n", o.id)); }
            for p in &self.spare { s.push_str(&format!("global persist $o{p}x{} = 0\r\n", o.id)); }
        }
        s
    }

    /// The profiles that have a place, the ones to come last.
    fn who(&self) -> Vec<i64> { self.opts.iter().flat_map(|o| o.of.iter().map(|x| x.0)).collect::<std::collections::BTreeSet<_>>().into_iter().chain(self.spare.iter().copied()).collect() }

    /// `[CommandListGachamodOptions]`, which the game runs every frame.
    pub fn section(&self) -> String {
        let mut s = String::from("\r\n; each profile has its own options of the mods it shares with another one\r\n[CommandListGachamodOptions]\r\n");
        s.push_str(&format!("if $ostamp != {}\r\n", self.stamp));
        for o in self.opts.iter() { for (p, v, _) in o.of.iter().filter(|x| x.0 != self.own) { s.push_str(&format!("  $o{p}x{} = {v}\r\n", o.id)); } }
        for p in self.who() { s.push_str(&format!("  $u{p} = {}\r\n", u8::from(!self.spare.contains(&p)))); }
        for o in &self.once { s.push_str(&format!("  $\\{} = {}\r\n", o.name, o.value)); }
        s.push_str(&format!("  $own = {}\r\n  $ostamp = {}\r\nendif\r\n", self.own, self.stamp));
        if self.swaps {
            s.push_str("if $own != $prof\r\n");
            for ns in self.spaces() { s.push_str(&format!("  run = CommandList\\{ns}\\GachamodOptions\r\n")); }
            for p in self.who() { s.push_str(&format!("  if $own == {p}\r\n    $u{p} = 1\r\n  endif\r\n")); }
            s.push_str("  $own = $prof\r\nendif\r\n");
        }
        s
    }

    fn spaces(&self) -> Vec<&str> { let mut v: Vec<&str> = self.opts.iter().map(|o| o.ns.as_str()).collect(); v.sort_unstable(); v.dedup(); v }

    /// The files that go beside live.ini: one for each ini, with its namespace.
    fn files(&self) -> Vec<(String, String)> {
        let who = self.who();
        let mut of: BTreeMap<&str, Vec<&Opt>> = BTreeMap::new();
        for o in self.opts.iter() { of.entry(&o.ns).or_default().push(o); }
        of.into_iter().map(|(ns, mine)| {
            let mut s = format!("; gachamod writes this file: the options of one mod, for each profile. Your changes here are replaced.\r\nnamespace = {ns}\r\n\r\n[CommandListGachamodOptions]\r\n");
            for (var, away) in [("own", true), ("prof", false)] {
                for p in &who {
                    let mine: Vec<&&Opt> = mine.iter().filter(|o| self.spare.contains(p) || o.of.iter().any(|x| x.0 == *p)).collect();
                    if mine.is_empty() { continue; }
                    let used = if away { String::new() } else { format!(" && $\\gachamod\\live\\u{p} == 1") };
                    s.push_str(&format!("if $\\gachamod\\live\\{var} == {p}{used}\r\n"));
                    for o in mine {
                        let (here, there) = (format!("${}", o.at.var.to_lowercase()), format!("$\\gachamod\\live\\o{p}x{}", o.id));
                        let (to, from) = if away { (there, here) } else { (here, there) };
                        s.push_str(&format!("  {to} = {from}\r\n"));
                    }
                    s.push_str("endif\r\n");
                }
            }
            (format!("{FILE}{}.ini", short(ns)), s)
        }).collect()
    }

    /// Put the files there, before the live.ini that calls them, and take away those it doesn't call any more.
    pub fn write(&self, dir: &Path) -> Result<()> {
        let files = self.files();
        // (live.ini is written at every pick)
        let all = { use std::hash::{Hash, Hasher}; let mut h = std::collections::hash_map::DefaultHasher::new(); (dir, &files).hash(&mut h); h.finish() };
        let there = |f: &(String, String)| std::fs::metadata(dir.join(&f.0)).is_ok_and(|m| m.len() == f.1.len() as u64);
        if WRITTEN.with(|w| w.get()) == all && files.first().is_none_or(there) && files.last().is_none_or(there) { return Ok(()); }
        for (name, text) in &files {
            let f = dir.join(name);
            if std::fs::read(&f).ok().as_deref() != Some(text.as_bytes()) { crate::xxmi::write_atomic(&f, text.as_bytes())?; }
        }
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if is_file(&n) && !files.iter().any(|f| f.0 == n) { let _ = std::fs::remove_file(e.path()); }
        }
        WRITTEN.with(|w| w.set(all));
        Ok(())
    }
}

/// One of the files `write` makes.
pub(super) fn is_file(name: &str) -> bool { name.strip_prefix(FILE).and_then(|n| n.strip_suffix(".ini")).is_some_and(|n| n.len() == 8 && n.bytes().all(|b| b.is_ascii_hexdigit())) }

/// live.ini without the options, which change without a reload (`menu::steady`).
pub(super) fn steady(text: &str) -> String {
    let mut skip = false;
    text.lines().filter(|l| {
        let t = l.trim();
        if t.starts_with('[') { skip = t == "[CommandListGachamodOptions]"; }
        !skip && variable(t).is_none()
    }).collect::<Vec<_>>().join("\n")
}
fn variable(line: &str) -> Option<&str> {
    if let Some(n) = line.strip_prefix("global persist $u").and_then(|l| l.split(' ').next()).filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) { return Some(n); }
    let n = line.strip_prefix("global persist $o")?.split(' ').next()?;
    n.split_once('x').is_some_and(|(p, h)| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) && h.len() == 8).then_some(n)
}

/// The options part of a live.ini.
pub(super) fn listed(text: &str) -> Loaded {
    let stamp = text.lines().find_map(|l| l.trim().strip_prefix("if $ostamp != ")?.parse().ok()).unwrap_or(0);
    let spare = text.lines().filter_map(|l| l.strip_prefix("  $u")?.strip_suffix(" = 0")?.parse().ok()).collect();
    Loaded { stamp, names: text.lines().filter_map(|l| variable(l.trim())).map(String::from).collect(), spare }
}
fn in_save(saved: &HashMap<String, String>) -> Loaded {
    let names = saved.keys().filter_map(|k| k.strip_prefix("gachamod\\live\\o")).filter(|n| n.as_bytes().first().is_some_and(u8::is_ascii_digit)).map(String::from).collect();
    Loaded { stamp: stamp_in(saved), names, spare: Vec::new() }
}
/// What a game has that read its live.ini before the one there now: it says so itself, once it saved.
pub(super) fn said(imp: &Path) -> Loaded { in_save(&saved(imp)) }

/// What the running game switches by itself, or the one that closed last did. None when it doesn't have gachamod's newest values.
fn in_game(db: &Db, game: &str) -> Option<Loaded> {
    let stamp = stamp_of(&load(db, game));
    let known = in_game_now(|l| l.iter().find(|s| s.game == game).map(|s| s.config.options.clone()));
    known.filter(|_| crate::launch::running(game)).filter(|k| k.stamp == stamp).or_else(|| Some(said(&crate::games::importer_dir(db, game).ok()?)).filter(|k| k.stamp == stamp))
}

/// Every option that profiles share is one the running game keeps for each of them. If not, what it saves after a switch can be the
/// profile's before, and the values of this one wait (profiles/values.rs).
pub(crate) fn all_by_the_game(db: &Db, game: &str) -> bool {
    in_game(db, game).is_some_and(|has| shared(db, game, &profile_lines(db, game)).iter().all(|o| o.on.iter().all(|p| has.names.contains(&format!("{p}x{}", o.id)))))
}

/// (mod, ini, variable) of the options the running game keeps for each profile: d3dx_user.ini has those of whichever is in use there.
pub(crate) fn kept_in_game(db: &Db, game: &str) -> HashSet<(String, String, String)> {
    let Some(has) = in_game(db, game) else { return HashSet::new() };
    shared(db, game, &profile_lines(db, game)).iter().filter(|o| o.of.iter().any(|x| has.names.contains(&format!("{}x{}", x.0, o.id))))
        .map(|o| { let (ini, var) = place(&o.at); (o.mod_id.clone(), ini, var) }).collect()
}

/// The values of a profile that the running game won't have by itself: other than what it saved last, and not switched by it. `from`:
/// the profile that was in use, or this one when an older version of it was put back, which no switch brings.
pub(crate) fn missing(db: &Db, game: &str, id: i64, from: Option<i64>) -> Vec<Once> {
    let Ok(imp) = crate::games::importer_dir(db, game) else { return Vec::new() };
    let has = if from == Some(id) { None } else { in_game(db, game) };
    let now = saved(&imp);
    // a profile made since the load has a place there and no values yet. After a load the file can still be the one from before it
    let used = value_in(&now, &format!("gachamod\\live\\u{id}")) == 1 || has.as_ref().is_some_and(|h| stamp_in(&now) != h.stamp && !h.spare.contains(&id));
    let other = |name: &str, at: &VarValue, v: &str| number(now.get(name).unwrap_or(&at.value)).as_deref() != Some(v);
    if from != Some(id) {
        // an option that no other profile has a value of is as this one left it, whatever a mod counts in it meanwhile
        return shared(db, game, &profile_lines(db, game)).iter().filter_map(|o| {
            let (_, v, _) = o.of.iter().find(|x| x.0 == id && x.2 && o.on.contains(&id))?;
            let name = full(&o.ns, &o.at.var);
            let by_itself = used && has.as_ref().is_some_and(|h| h.names.contains(&format!("{id}x{}", o.id)));
            (!by_itself && other(&name, &o.at, v)).then(|| Once { mod_id: o.mod_id.clone(), name, value: v.clone(), kept: false })
        }).collect();
    }
    let mut out = Vec::new();
    for (mod_id, vals) in crate::profiles::options(db, id) {
        let Some(m) = crate::library::get(db, game, &mod_id).ok().filter(|m| m.loaded()) else { continue };
        for (at, ns) in &known(&imp, &m, &now, &vals) {
            let Some(v) = vals.iter().find(|v| values_match(v, at)).and_then(|v| number(&v.value)) else { continue };
            let name = full(ns, &at.var);
            if other(&name, at, &v) { out.push(Once { mod_id: mod_id.clone(), name, value: v, kept: false }); }
        }
    }
    out
}

/// live.ini written again in the middle of something else, whose bar and numbers the player sees.
fn quietly(db: &Db, game: &str, store: &Store) -> bool { crate::progress::aside(0.0, 0.0, || write_live_ini(db, game, store)).is_ok() }

/// gachamod's own values count from the game's next load on, `once` among them. False when nothing in the game can take them (switching
/// in game is off).
pub(crate) fn renew(db: &Db, game: &str, once: Vec<Once>) -> bool {
    let mut store = load(db, game);
    if store.groups.is_empty() { return false; }
    let old = store.ostamp;
    while store.ostamp == old || store.ostamp < 2 { store.ostamp = u32::from_str_radix(&crate::library::new_id().replace('-', "")[..6], 16).unwrap_or(1) % STAMPS; }
    store.once = once;
    save(db, game, &store).is_ok() && quietly(db, game, &store)
}

/// A mod that was turned on while the game runs gets the options it had, with the load that brings it.
pub(crate) fn with_the_mod(db: &Db, game: &str, m: &ModEntry, vals: &[VarValue]) -> bool {
    let Ok(imp) = crate::games::importer_dir(db, game) else { return false };
    let mut once = load(db, game).once;
    once.retain(|o| o.mod_id != m.id);
    let own: Vec<Once> = options_of(&imp, m).iter().filter_map(|(at, ns)| {
        Some(Once { mod_id: m.id.clone(), name: full(ns, &at.var), value: number(&vals.iter().find(|v| values_match(v, at))?.value)?, kept: true })
    }).collect();
    // one it can't name stays with the library, for when the game is closed
    let all = own.len() == vals.len();
    once.extend(own.into_iter().map(|o| Once { kept: all, ..o }));
    renew(db, game, once)
}

/// The game closed with another profile's options than those of the one in use: it crashed after a switch, or never heard of it. Some(false): only
/// a profile was made meanwhile that has no values there yet.
pub(crate) fn left_with_others(db: &Db, game: &str) -> Option<bool> {
    let now = saved(&crate::games::importer_dir(db, game).ok()?);
    if stamp_in(&now) != stamp_of(&load(db, game)) { return None; }
    if value_in(&now, "gachamod\\live\\own") != profile_in_use(db, game) { return Some(true); }
    profile_lines(db, game).iter().any(|p| value_in(&now, &format!("gachamod\\live\\u{}", p.id)) != 1).then_some(false)
}

/// A profile was made, or got other mods: live.ini has them for the game's next load.
pub(crate) fn refresh(db: &Db, game: &str) {
    let store = load(db, game);
    if !store.groups.is_empty() { quietly(db, game, &store); }
}

/// The game may have saved: every profile gets the options the game has for it.
pub(crate) fn read(db: &Db, game: &str) {
    let mut store = load(db, game);
    let Ok(imp) = crate::games::importer_dir(db, game) else { return };
    let now = saved(&imp);
    if stamp_in(&now) != stamp_of(&store) { return; }
    if !store.once.is_empty() {
        for id in store.once.iter().filter(|o| o.kept).map(|o| &o.mod_id).collect::<HashSet<_>>() { let _ = crate::library::drop_kept(db, game, id); }
        crate::profiles::options_arrived(db, game);
        store.once.clear();
        let _ = save(db, game, &store);
    }
    let own = value_in(&now, "gachamod\\live\\own");
    for o in shared(db, game, &profile_lines(db, game)).iter() {
        for (p, had, own_value) in &o.of {
            if *p != own && value_in(&now, &format!("gachamod\\live\\u{p}")) != 1 { continue; }
            let name = if *p == own { full(&o.ns, &o.at.var) } else { format!("gachamod\\live\\o{p}x{}", o.id) };
            let Some(v) = now.get(&name).and_then(|v| number(v)) else { continue };
            if v != *had || !own_value { crate::profiles::set_option(db, *p, &o.mod_id, &VarValue { value: v, ..o.at.clone() }); }
        }
    }
    // it saved well after the switch and still has the other profile: the message was lost
    let active = profile_in_use(db, game);
    if own != active && crate::launch::running(game) && saved_ms(&imp).is_some_and(|at| at > store.switched + 5000) { queue_mark(game, active); }
}
