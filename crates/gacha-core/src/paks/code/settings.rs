//! The settings of a mod's program: the ini beside it, read and changed one value at a time, with every comment, blank line and key
//! nobody here knows left as it is. What a setting is called and what it can be is the window's (src/screens/library/modset/known.ts),
//! so a mod is described there without a line here. The copy in the mod's folder is the one that changes, and the game's follows with
//! the next look at its folder (place.rs), like a hand-made change goes the other way.
use super::*;
use std::ops::Range;

/// A mod whose program and settings have different names, so nothing but this says that they belong together.
pub(crate) struct Known { dll: &'static str, ini: &'static str, pub name: &'static str, pub author: &'static str, pub page: u64, lends: Lends }
/// A setting that needs a line in the game's own settings file, which goes in and out with the mod (placed.rs).
struct Lends { key: &'static str, file: &'static str, text: &'static str }

/// Prompts with a PlayStation controller's buttons, always: the game's own switch for it.
pub(crate) const PS_ICONS: &str = "[ConsoleVariables]\nSP.KeyIcon.ForceDeviceSet=2\n";
const KNOWN: &[Known] = &[Known {
    dll: "dsound.dll", ini: "SilverPalaceDualSense.ini", name: "Native PS5 and PS4 Controller", author: "MaTaReaL", page: 756981,
    // its program writes that line too, and never takes it out again
    lends: Lends { key: "ForcePS5Icons", file: "Engine.ini", text: PS_ICONS },
}];
/// The mod this program beside a game's exe is of.
pub(crate) fn known_at(f: &Path) -> Option<&'static Known> {
    let name = f.file_name()?.to_string_lossy().into_owned();
    KNOWN.iter().find(|k| k.dll.eq_ignore_ascii_case(&name) && f.is_file() && f.with_file_name(k.ini).is_file())
}
/// An ini of one of them.
pub(super) fn is_known(rel: &str) -> bool { KNOWN.iter().any(|k| k.ini.eq_ignore_ascii_case(rel)) }
impl Known { pub(super) fn files(&self, dll: &Path) -> [PathBuf; 2] { [dll.to_path_buf(), dll.with_file_name(self.ini)] } }
/// The lines this mod needs in one of the game's settings files, by the file's name.
pub(crate) fn lends(dir: &Path) -> Option<(&'static str, &'static str)> {
    parts(dir).iter().find_map(|p| {
        let k = KNOWN.iter().find(|k| p.rel.eq_ignore_ascii_case(k.ini))?;
        let b = std::fs::read(&p.path).ok()?;
        let on = spots(&b).into_iter().find(|s| s.key.eq_ignore_ascii_case(k.lends.key)).is_some_and(|s| &b[s.at] == b"1");
        on.then_some((k.lends.file, k.lends.text))
    })
}

// ── one ini ──

struct Spot { section: String, key: String, /** Where its value is. */ at: Range<usize> }

/// Every setting of an ini. In bytes: whatever letters the comments are written in stay what they are.
fn spots(b: &[u8]) -> Vec<Spot> {
    let (mut out, mut section, mut from) = (Vec::new(), String::new(), 0);
    let blank = |c: &u8| c.is_ascii_whitespace();
    let text = |b: &[u8]| String::from_utf8_lossy(b.trim_ascii()).into_owned();
    for line in b.split_inclusive(|c| *c == b'\n') {
        let (start, l) = (from, line.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(line));
        let start = start + line.len() - l.len();
        from += line.len();
        let t = l.trim_ascii();
        if t.is_empty() || matches!(t[0], b';' | b'#') { continue; }
        if t[0] == b'[' && t.ends_with(b"]") { section = text(&t[1..t.len() - 1]); continue; }
        let Some(eq) = l.iter().position(|c| *c == b'=') else { continue };
        let rest = &l[eq + 1..];
        // a comment behind the value stays there
        let end = (1..rest.len()).find(|i| rest[*i] == b';' && blank(&rest[i - 1])).unwrap_or(rest.len());
        let value = rest[..end].trim_ascii();
        let lead = if value.is_empty() { 0 } else { rest.iter().position(|c| !blank(c)).unwrap_or(0) };
        out.push(Spot { section: section.clone(), key: text(&l[..eq]), at: start + eq + 1 + lead..start + eq + 1 + lead + value.len() });
    }
    out
}

/// A setting as it is now, or as it should be.
#[derive(Debug, Clone, Default, PartialEq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Value { #[serde(default)] pub section: String, pub key: String, pub value: String }

/// `b` with this value in it, or None when it has no such setting.
fn with(b: &[u8], v: &Value) -> Option<Vec<u8>> {
    let there: Vec<Spot> = spots(b).into_iter().filter(|s| s.section.eq_ignore_ascii_case(&v.section) && s.key.eq_ignore_ascii_case(&v.key)).collect();
    if there.is_empty() { return None; }
    let mut out = b.to_vec();
    // from the end, so the places before it stay where they are
    for s in there.iter().rev() { out.splice(s.at.clone(), v.value.bytes()); }
    Some(out)
}
/// A number, a switch, a colour or a word. Never a way to another file: some of these programs load one they are told about.
fn is_plain(v: &str) -> bool { v.len() <= 64 && v.chars().all(|c| c.is_alphanumeric() || " .,+-#_".contains(c)) && !v.rsplit_once('.').is_some_and(|(_, e)| e.chars().any(char::is_alphabetic)) }

/// The new version's ini with the player's values, when it has settings the old one didn't and all it had. None: the old file does.
pub(super) fn merged(old: &[u8], new: &[u8]) -> Option<Vec<u8>> {
    let names = |b: &[u8]| -> Option<BTreeSet<(String, String)>> { let l: Vec<_> = spots(b).into_iter().map(|s| (low(&s.section), low(&s.key))).collect(); let all: BTreeSet<_> = l.iter().cloned().collect(); (all.len() == l.len()).then_some(all) };
    let (had, has) = (names(old)?, names(new)?);
    if had.is_empty() || had == has || !had.is_subset(&has) { return None; }
    let mut out = new.to_vec();
    for s in spots(old) { out = with(&out, &Value { value: String::from_utf8(old[s.at.clone()].to_vec()).ok()?, section: s.section, key: s.key })?; }
    Some(out)
}

// ── for the window ──

/// An ini of a mod's program.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ini { /** Its place beside the game's exe. */ pub file: String, pub values: Vec<Value> }

fn inis(dir: &Path) -> Vec<Part> { parts_in(dir, true).into_iter().filter(|p| ext(&p.rel) == "ini" && std::fs::metadata(&p.path).is_ok_and(|m| m.len() < 1 << 20)).collect() }
fn dir_of(db: &Db, game: &str, id: &str) -> Result<PathBuf> { Ok(PathBuf::from(crate::library::get(db, game, id)?.path)) }
fn stuck<T>(_: T) -> Error { Error::Db("The local database is stuck after an earlier error. Restart gachamod".into()) }

/// The settings of this mod's programs, as the game's copy has them by now.
pub fn read(db: &Shared, game: &str, id: &str) -> Result<Vec<Ini>> {
    let d = db.lock().map_err(stuck)?;
    super::super::fetch_settings(&d, game, &[]);
    let mut out: Vec<Ini> = Vec::new();
    for p in inis(&dir_of(&d, game, id)?) {
        if out.iter().any(|i| i.file.eq_ignore_ascii_case(&p.rel)) { continue; }
        let b = std::fs::read(&p.path)?;
        out.push(Ini { file: p.rel, values: spots(&b).into_iter().map(|s| Value { value: String::from_utf8_lossy(&b[s.at]).into_owned(), section: s.section, key: s.key }).collect() });
    }
    Ok(out)
}

/// Change these settings in one of a mod's inis: all of them or none. In the game with the next look at its folder; its program reads
/// them when the game starts.
pub fn set(db: &Shared, game: &str, id: &str, file: &str, values: &[Value]) -> Result<Vec<Ini>> {
    if let Some(v) = values.iter().find(|v| !is_plain(&v.value)) { return Err(Error::Invalid(format!("{} can't be set to that", v.key))); }
    {
        let d = db.lock().map_err(stuck)?;
        super::super::fetch_settings(&d, game, &[]);
        let here: Vec<Part> = inis(&dir_of(&d, game, id)?).into_iter().filter(|p| p.rel.eq_ignore_ascii_case(file)).collect();
        if here.is_empty() { return Err(Error::Invalid(format!("{} isn't in the mod anymore", file.rsplit('/').next().unwrap_or(file)))); }
        for p in here {
            let mut b = std::fs::read(&p.path)?;
            for v in values { b = with(&b, v).ok_or_else(|| Error::Invalid(format!("{} isn't in {} anymore", v.key, file.rsplit('/').next().unwrap_or(file))))?; }
            crate::xxmi::write_atomic(&p.path, &b)?;
        }
    }
    super::super::later(game);
    crate::placed::later(game);
    read(db, game, id)
}
