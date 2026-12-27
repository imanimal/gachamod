//! What another manager is set to, where gachamod has a place for it and the player hasn't set that here: read with the
//! manager's mods, named on the page before the click, taken in the same step, and put back by the same Undo.
//! Owner: MODTOOLS area (docs/spec.md, "Moving from other managers"; docs/managers.md has what each one keeps).
//!
//! Only what the player changed in the manager counts: a value it starts with says nothing about them. English doesn't
//! either, since most of them save it by themselves. Never read: accounts, keys, tokens, telemetry, and a switch that
//! shows adult mods (only one that hides them all comes along). Programs a manager starts are only named as left behind.
//! Launch arguments come along when the player ticked them. ReShade's and OptiScaler's files come, their switches stay
//! off, since each needs the player's own yes to its warning (reshade.rs).

use super::*;
use crate::reshade;
use serde_json::json;

const HIDDEN: &str = "characters.hidden";
const CREATORS: &str = "creators";
const NSFW: &str = "ui.nsfw";
/// The zoom steps of gachamod's window (src/lib/zoom.ts).
const ZOOMS: [f64; 11] = [0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0];
/// A preset is a few KB of text.
const MAX_LOOK: u64 = 2 * 1024 * 1024;

/// Something a manager is set to, as the page names it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Setting {
    /// "language", "scheme", "zoom", "hideAdult", "reload", "newOff", "keepBoth", "epicVia", "hidden", "creators",
    /// "reshade", "optiscaler", "args".
    pub what: String,
    pub value: String,
    pub count: u32,
    /// Kept by the window (localStorage), under this key: only the window knows whether the player has set it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Take {
    /// A setting in the database: what the page calls it, its key, its value.
    Key(&'static str, String, String),
    /// One the window keeps: what the page calls it, its key, its value.
    Window(&'static str, &'static str, String),
    /// Characters it doesn't show, by any name.
    Hidden(Vec<String>),
    /// GameBanana members it has as favourites.
    Creators(Vec<(u64, String)>),
    /// ReShade presets.
    Looks(Vec<PathBuf>),
    /// OptiScaler's settings file.
    Scaler(PathBuf),
    /// Arguments for what Play starts. Only when the player ticked them.
    Args(String),
}

impl Take {
    pub(super) fn shown(&self) -> Setting {
        let s = |what: &str, value: String, n: usize, key: Option<&str>| Setting { what: what.into(), value, count: n as u32, key: key.map(str::to_string) };
        match self {
            Take::Key(what, _, v) => s(what, v.clone(), 1, None),
            Take::Window(what, key, v) => s(what, v.clone(), 1, Some(key)),
            Take::Hidden(names) => s("hidden", names.join(", "), names.len(), None),
            Take::Creators(list) => s("creators", list.iter().map(|c| c.1.as_str()).collect::<Vec<_>>().join(", "), list.len(), None),
            Take::Looks(files) => s("reshade", files.iter().map(|f| stem(f)).collect::<Vec<_>>().join(", "), files.len(), None),
            Take::Scaler(_) => s("optiscaler", String::new(), 1, None),
            Take::Args(a) => s("args", a.clone(), 1, None),
        }
    }
}

/// What an import did to gachamod's settings, for its Undo.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SettingsBack {
    pub keys: Vec<KeyBack>,
    /// For the window: (key, value). It takes the ones it has nothing for, and leaves only those in here.
    pub window: Vec<(String, String)>,
    /// Files put in gachamod's own folder: (path, sha256).
    pub files: Vec<(String, String)>,
    /// Arguments written to XXMI Launcher's settings, which had none.
    pub xxmi_args: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct KeyBack {
    pub key: String,
    /// The text saved before, None when there was none.
    pub was: Option<String>,
    pub now: String,
    /// What went into a setting that holds several things, to take only that out when the player changed it since.
    pub added: Option<Value>,
}

impl SettingsBack {
    pub fn is_empty(&self) -> bool { self.keys.is_empty() && self.window.is_empty() && self.files.is_empty() && self.xxmi_args.is_none() }
}

// ── what is still open here ──

fn unset(db: &Db, key: &str) -> bool { db.setting(key).ok().flatten().is_none_or(|v| v.trim().is_empty()) }

/// The takes that would change something: nothing the player has set, or an earlier import settled.
pub(super) fn open(db: &Db, game: &str, takes: Vec<Take>, settled: bool) -> Vec<Take> {
    takes.into_iter().filter(|t| !settled || matches!(t, Take::Args(_))).filter_map(|t| still_open(db, game, t)).collect()
}

fn still_open(db: &Db, game: &str, t: Take) -> Option<Take> {
    match t {
        Take::Key(what, key, v) => (unset(db, &key) && (key != NSFW || unset(db, "ui.nsfw.ratings"))).then_some(Take::Key(what, key, v)),
        // the window knows
        Take::Window(..) => Some(t),
        Take::Hidden(names) => {
            let now: Value = db.setting_json(HIDDEN).ok()?.unwrap_or_default();
            if now.get(game).and_then(Value::as_array).is_some_and(|a| !a.is_empty()) { return None; }
            let m = library::matcher(db, game).ok()?;
            let mut known: Vec<String> = names.iter().filter_map(|n| m.exact(n)).map(|n| n.trim().to_lowercase()).collect();
            known.sort();
            known.dedup();
            (!known.is_empty()).then_some(Take::Hidden(known))
        }
        Take::Creators(mut list) => {
            let now: Value = db.setting_json(CREATORS).ok()?.unwrap_or_default();
            list.retain(|(id, _)| now.get(id.to_string()).is_none());
            (!list.is_empty()).then_some(Take::Creators(list))
        }
        Take::Looks(mut files) => {
            reshade::way(game)?;
            let here: Vec<Vec<u8>> = files_with_ext(&looks_dir(db, game), "ini").iter().filter_map(|f| fs::read(f).ok()).collect();
            files.retain(|f| fs::read(f).is_ok_and(|b| !here.contains(&b)));
            (!files.is_empty()).then_some(Take::Looks(files))
        }
        Take::Scaler(file) => (reshade::scales(game) && !scaler_file(db, game).exists()).then_some(Take::Scaler(file)),
        Take::Args(a) => {
            let c = launch::config(db, game).ok()?;
            // with an exe of the player's own set, they would be that program's
            (c.args.trim().is_empty() && c.custom_exe.is_none_or(|e| e.trim().is_empty())).then_some(Take::Args(a))
        }
    }
}

fn home(db: &Db, game: &str) -> PathBuf { reshade::home(&crate::pack::data_dir_of(db), game) }
fn looks_dir(db: &Db, game: &str) -> PathBuf { home(db, game).join("presets") }
fn scaler_file(db: &Db, game: &str) -> PathBuf { home(db, game).join("OptiScaler.ini") }

// ── taking them, and putting them back ──

/// Take what is open. A setting that can't be taken is said, and the rest still comes.
pub(super) fn apply(db: &Db, game: &str, takes: Vec<Take>, opts: &MigrateOptions, out: &mut MigrateResult) {
    for t in takes {
        if matches!(t, Take::Args(_)) && !opts.args { continue; }
        // it is the language on screen already
        if matches!(&t, Take::Key("language", _, v) if opts.lang.as_deref() == Some(v.as_str())) { continue; }
        match take(db, game, &t, &mut out.undo.settings) {
            Ok(true) => out.settings.push(t.shown()),
            Ok(false) => {}
            Err(e) => out.notes.push(format!("Couldn't bring in a setting from {}: {e}", out.manager)),
        }
    }
}

fn take(db: &Db, game: &str, t: &Take, back: &mut SettingsBack) -> Result<bool> {
    match t {
        Take::Key(_, key, v) => {
            let was = db.setting(key)?;
            db.set_setting(key, v)?;
            back.keys.push(KeyBack { key: key.clone(), was, now: v.clone(), added: None });
        }
        Take::Window(_, key, v) => back.window.push((key.to_string(), v.clone())),
        Take::Hidden(names) => return add_to(db, HIDDEN, json!({ game: names }), back),
        Take::Creators(list) => {
            let new: serde_json::Map<String, Value> = list.iter().map(|(id, name)| (id.to_string(), json!({ "id": id, "name": name, "fav": true }))).collect();
            return add_to(db, CREATORS, Value::Object(new), back);
        }
        Take::Looks(files) => {
            let dir = looks_dir(db, game);
            fs::create_dir_all(&dir)?;
            for f in files {
                let Some(text) = look(f) else { continue };
                let base = crate::install::sanitize_name(&stem(f));
                let name = std::iter::once(base.clone()).chain((2..100).map(|n| format!("{base} {n}"))).find(|n| !dir.join(format!("{n}.ini")).exists()).unwrap_or_else(|| base.clone());
                put_file(&dir.join(format!("{name}.ini")), &text, back)?;
            }
        }
        Take::Scaler(f) => {
            let Some(text) = scaler(f) else { return Ok(false) };
            fs::create_dir_all(home(db, game))?;
            put_file(&scaler_file(db, game), text.as_bytes(), back)?;
        }
        Take::Args(a) => {
            let g = games::require_def(game)?;
            if g.xxmi && games::paths(db, game)?.via_xxmi {
                let root = db.setting("xxmi.root")?.filter(|s| !s.is_empty());
                crate::xxmi::set_importer_config(root.as_deref(), g.importer, &json!({ "Importer": { "launch_options": a } }))?;
                back.xxmi_args = Some(a.clone());
            } else { return add_to(db, &format!("{game}.launch"), json!({ "args": a }), back); }
        }
    }
    Ok(true)
}

fn put_file(to: &Path, bytes: &[u8], back: &mut SettingsBack) -> Result<()> {
    crate::xxmi::write_atomic(to, bytes)?;
    if let Some(sha) = crate::ingame_files::sha(to) { back.files.push((to.to_string_lossy().into(), sha)); }
    Ok(())
}

/// Add `new`'s entries to a setting that is a JSON object. False when what is saved there isn't one: it stays.
fn add_to(db: &Db, key: &str, new: Value, back: &mut SettingsBack) -> Result<bool> {
    let was = db.setting(key)?;
    let mut all = match was.as_deref().map(str::trim).filter(|w| !w.is_empty()) {
        None => serde_json::Map::new(),
        Some(w) => match serde_json::from_str(w) { Ok(Value::Object(o)) => o, _ => return Ok(false) },
    };
    for (k, v) in new.as_object().into_iter().flatten() { all.insert(k.clone(), v.clone()); }
    let now = Value::Object(all).to_string();
    db.set_setting(key, &now)?;
    back.keys.push(KeyBack { key: key.into(), was, now, added: Some(new) });
    Ok(true)
}

/// Put every setting back as it was. One the player changed since keeps their change, without what the import added.
pub(super) fn undo(db: &Db, game: &str, b: &SettingsBack, notes: &mut Vec<String>) {
    for k in b.keys.iter().rev() {
        let now = db.setting(&k.key).ok().flatten();
        let done = if now.as_deref() == Some(k.now.as_str()) {
            match &k.was { Some(w) => db.set_setting(&k.key, w), None => db.clear_setting(&k.key) }
        } else if let (Some(added), Some(mut cur)) = (&k.added, now.and_then(|n| serde_json::from_str::<Value>(&n).ok())) {
            take_out(&mut cur, added);
            db.set_setting(&k.key, &cur.to_string())
        } else { Ok(()) };
        if let Err(e) = done { notes.push(format!("Couldn't put a setting back: {e}")); }
    }
    if let Some(a) = &b.xxmi_args {
        let back = || -> Result<()> {
            if launch::config(db, game)?.args != *a { return Ok(()); }
            let root = db.setting("xxmi.root")?.filter(|s| !s.is_empty());
            crate::xxmi::set_importer_config(root.as_deref(), games::require_def(game)?.importer, &json!({ "Importer": { "launch_options": "" } }))
        };
        if let Err(e) = back() { notes.push(format!("Couldn't put a setting back: {e}")); }
    }
    let root = home(db, game);
    for (path, sha) in &b.files {
        let p = Path::new(path);
        // a preset the player changed in the game since is theirs
        if !crate::install::strictly_inside(&root, p) || crate::ingame_files::sha(p).as_deref() != Some(sha.as_str()) { continue; }
        let _ = fs::remove_file(p);
    }
    if !b.files.is_empty() {
        // only the ones left empty go
        for d in [Some(root.join("presets")), Some(root.clone()), root.parent().map(Path::to_path_buf)].into_iter().flatten() { let _ = fs::remove_dir(d); }
    }
}

/// Take what was added out of a value the player changed since: entries as they were added, and list items by themselves.
fn take_out(cur: &mut Value, added: &Value) {
    let (Some(cur), Some(added)) = (cur.as_object_mut(), added.as_object()) else { return };
    for (k, v) in added {
        let gone = match (cur.get_mut(k), v) {
            (Some(Value::Array(list)), Value::Array(mine)) => { list.retain(|x| !mine.contains(x)); list.is_empty() }
            (Some(x), v) => x == v,
            (None, _) => false,
        };
        if gone { cur.remove(k); }
    }
}

// ── files ──

/// A path on one of this PC's drives. Anything else isn't even looked at: asking Windows about a folder on another
/// computer signs in to it.
fn here(p: &str) -> Option<PathBuf> {
    let p = p.trim();
    let b = p.as_bytes();
    let own = (b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/')) || (cfg!(not(windows)) && p.starts_with('/') && !p.starts_with("//"));
    own.then(|| PathBuf::from(p))
}

/// A ReShade preset with something in it. ReShade's own settings file and an empty preset are none.
fn look(p: &Path) -> Option<Vec<u8>> {
    if !fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() <= MAX_LOOK) { return None; }
    let b = fs::read(p).ok()?;
    let on = String::from_utf8_lossy(&b).lines().any(|l| l.trim_start().strip_prefix("Techniques=").is_some_and(|t| !t.trim().is_empty()));
    on.then_some(b)
}

fn looks_in(dirs: &[PathBuf], not: &[&str]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for f in dirs.iter().flat_map(|d| files_with_ext(d, "ini")) {
        let name = name_of(&f).to_lowercase();
        if name == "reshade.ini" || name == "optiscaler.ini" || not.contains(&name.as_str()) || out.len() == 40 { continue; }
        if look(&f).is_some() { out.push(f); }
    }
    out
}

/// OptiScaler's settings without what makes it load other files: a path set in there, and its own switches for plugins.
fn scaler(p: &Path) -> Option<String> {
    if !fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() <= MAX_LOOK) { return None; }
    let text = crate::ini::decode(&fs::read(p).ok()?);
    let out: Vec<String> = text.trim_start_matches('\u{feff}').lines().map(|l| {
        let Some((k, v)) = l.split_once('=').filter(|_| !l.trim_start().starts_with([';', '['])) else { return l.to_string() };
        let (key, v) = (k.trim().to_lowercase(), v.trim().to_lowercase());
        let loads = v.contains(['\\', '/', ':']) || v.contains(".dll") || v.contains(".asi") || key.starts_with("load") || key == "path";
        if loads && v != "auto" { format!("{}=auto", k.trim_end()) } else { l.to_string() }
    }).collect();
    out.iter().any(|l| l.trim_start().starts_with('[')).then(|| out.join("\r\n") + "\r\n")
}

// ── words other managers use ──

/// The language as gachamod names it, when it has it. None for English, which most of them save by themselves.
fn language(s: &mut Source, v: Option<String>) {
    let l = match v.unwrap_or_default().trim().to_lowercase().replace('_', "-").as_str() {
        "zh" | "zh-cn" | "cn" | "zh-hans" | "chinesesimplified" => "zh-CN",
        "zh-tw" | "zh-hant" | "zh-hk" => "zh-TW",
        "ja" | "jp" | "ja-jp" => "ja",
        "ko" | "kr" | "ko-kr" => "ko",
        "es" | "es-es" | "es-419" => "es",
        "pt-br" | "pt" => "pt-BR",
        "ru" | "ru-ru" | "russian" => "ru",
        _ => return,
    };
    s.takes.push(Take::Key("language", "ui.lang".into(), l.into()));
}

/// Dark comes along, light doesn't: here Windows' setting decides, and nobody gets a light window from another program's.
fn scheme(s: &mut Source, v: Option<String>, start: &str) {
    let v = v.unwrap_or_default().trim().to_lowercase();
    if v != start && v == "dark" { s.takes.push(Take::Window("scheme", "gm.schemeMode", v)); }
}

/// `z`: 1.25 for 125%, taken to the nearest of the window's steps.
fn zoom(s: &mut Source, z: Option<f64>) {
    let Some(z) = z.filter(|z| z.is_finite() && (0.5..=3.0).contains(z)) else { return };
    let Some(near) = ZOOMS.iter().copied().min_by(|a, b| (a - z).abs().total_cmp(&(b - z).abs())).filter(|n| *n != 1.0) else { return };
    s.takes.push(Take::Window("zoom", "gm.zoom", near.to_string()));
}

fn hide_adult(s: &mut Source, hides: bool) { if hides { s.takes.push(Take::Key("hideAdult", NSFW.into(), "hide".into())); } }

fn hidden(s: &mut Source, names: Vec<String>) { if !names.is_empty() { s.takes.push(Take::Hidden(names)); } }

/// Arguments on one line, of a length somebody would type.
fn args(s: &mut Source, a: Option<String>) {
    let a = a.unwrap_or_default().trim().to_string();
    if !a.is_empty() && a.chars().count() <= 500 && !a.chars().any(char::is_control) { s.takes.push(Take::Args(a)); }
}

fn number(v: Option<&Value>) -> Option<f64> { v.and_then(|x| x.as_f64().or_else(|| x.as_str()?.trim().parse().ok())) }

fn filled_in(v: Option<&Value>) -> bool {
    match v { Some(Value::Object(o)) => !o.is_empty(), Some(Value::Array(a)) => !a.is_empty(), Some(Value::String(s)) => !s.trim().is_empty(), _ => false }
}

/// A character's name as a manager keeps it by an id ("RaidenShogun", "red-rose").
fn spaced(id: &str) -> String { crate::managers::peaky_character(&id.replace(['-', '_'], " ")) }

// ── each manager ──

/// JASM: `LocalSettings.json` of the game, every value JSON in a string: `AppSettings` {Language}, `AppBackgroundRequestedTheme`
/// ("Light", "Dark", "Default"), `CharacterOverviewOptions_character` {HiddenCharacters, PinedCharacters: internal names}.
/// Characters turned off for good are in `GameService.json` (`CharacterOverrides` {<name>: {IsDisabled}}), ones the player
/// made in its `CustomModObjects`, and `commands.json` has programs to start.
pub(super) fn jasm(s: &mut Source, dir: &Path) {
    let v = read_json(&dir.join("LocalSettings.json")).unwrap_or_default();
    let part = |k: &str| get(&v, k).map(unwrap_json).unwrap_or_default();
    language(s, text(&part("AppSettings"), &["Language"]));
    scheme(s, part("AppBackgroundRequestedTheme").as_str().map(str::to_string), "default");
    let shown = part("CharacterOverviewOptions_character");
    let of_game = read_json(&dir.join("GameService.json")).unwrap_or_default();
    let mut names = strings(get(&shown, "HiddenCharacters"));
    names.extend(get(&of_game, "CharacterOverrides").and_then(Value::as_object).into_iter().flatten().filter(|(_, o)| get(o, "IsDisabled") == Some(&Value::Bool(true))).map(|(k, _)| k.clone()));
    hidden(s, names.iter().map(|n| spaced(n)).collect());
    if filled_in(get(&shown, "PinedCharacters")) { s.left.push("pinned"); }
    if get(&of_game, "CustomModObjects").and_then(Value::as_object).is_some_and(|o| o.values().any(|x| filled_in(Some(x)))) { s.left.push("ownCharacters"); }
    if filled_in(read_json(&dir.join("commands.json")).as_ref().and_then(|c| get(c, "Commands"))) { s.left.push("commands"); }
}

/// XX Mod Manager: `theme` ("dark" to start with). Its `language` starts as Chinese for everybody, so it says nothing.
pub(super) fn xxmm(s: &mut Source, cfg: &Value) { scheme(s, text(cfg, &["theme"]), "dark"); }

/// Integrated Mod Manager: `config.json` beside the games' files has `lang` ("cn", "ru", "jp", "kr") and `online.nsfw`
/// (0 leaves adult mods out, 1 blurs, 2 shows; `nsfw` before 4.0), the game's own file `settings` {hotReload: 0 when off,
/// customCategories}.
pub(super) fn imm(s: &mut Source, dir: &Path, game: &str, own: &Value) {
    let all = read_json(&dir.join("config.json")).unwrap_or_default();
    language(s, text(&all, &["lang"]));
    let nsfw = get(&all, "online").and_then(|o| get(o, "nsfw")).or_else(|| get(&all, "nsfw"));
    hide_adult(s, nsfw.and_then(Value::as_i64) == Some(0));
    let set = get(own, "settings").cloned().unwrap_or_default();
    if get(&set, "hotReload").and_then(Value::as_i64) == Some(0) { s.takes.push(Take::Key("reload", format!("{game}.autoReload"), "0".into())); }
    if filled_in(get(&set, "customCategories")) { s.left.push("categories"); }
}

/// WZMM: `settings.json` {language, nsfwMode ("show", "blur ...", "hide"), favoriteAuthors: [{id, name}], GameBanana's}.
pub(super) fn wzmm(s: &mut Source, cfg: &Value) {
    language(s, text(cfg, &["language"]));
    hide_adult(s, text(cfg, &["nsfwMode"]).as_deref() == Some("hide"));
    let list: Vec<(u64, String)> = get(cfg, "favoriteAuthors").and_then(Value::as_array).into_iter().flatten().take(500)
        .filter_map(|a| Some((text(a, &["id"])?.parse().ok().filter(|n: &u64| *n > 0)?, text(a, &["name"])?.chars().take(100).collect()))).collect();
    if !list.is_empty() { s.takes.push(Take::Creators(list)); }
}

/// ModDeck: `settings.json` `ui.language` ("auto" follows Windows) and the game's `launchArgs`; `characters.json`
/// `games.<id>.<folder>` {hidden, canonicalEnName, displayName}.
pub(super) fn moddeck(s: &mut Source, dir: &Path, settings: &Value, gid: &str) {
    language(s, get(settings, "ui").and_then(|u| text(u, &["language"])));
    args(s, get(settings, "games").and_then(|g| get(g, gid)).and_then(|g| text(g, &["launchArgs"])));
    let chars = read_json(&dir.join("characters.json")).unwrap_or_default();
    let list = get(&chars, "games").and_then(|g| get(g, gid)).and_then(Value::as_object);
    hidden(s, list.into_iter().flatten().filter(|(_, c)| get(c, "hidden") == Some(&Value::Bool(true)))
        .map(|(folder, c)| text(c, &["canonicalEnName", "displayName"]).unwrap_or_else(|| library::display_folder(folder).to_string())).collect());
}

/// Mod 管家: `config.json`: `theme` ("dark" to start with), and per game `thumb_overrides` {<mod's path from Mods>: a
/// picture's path} and `pinned_chars`. Its `lang` starts as Chinese for everybody.
pub(super) fn butler(s: &mut Source, all: &Value, game: &Value) {
    scheme(s, text(all, &["theme"]), "dark");
    for (id, p) in get(game, "thumb_overrides").and_then(Value::as_object).into_iter().flatten().take(5000) {
        if let Some(p) = p.as_str().and_then(here) { s.pictures.push((vec![Ref::Rel(id.clone())], p)); }
    }
    if filled_in(get(game, "pinned_chars")) { s.left.push("pinned"); }
}

/// Nahida Desktop: table `setting` (key, value): `general_language`, `general_theme` ("system" to start with),
/// `general_ui_scale` ("125"). Only these keys are asked for: others there are passwords and tokens.
pub(super) fn nahida(s: &mut Source, c: &Connection) {
    let get = |k: &str| c.query_row("SELECT value FROM setting WHERE key = ?1", [k], |r| r.get::<_, Option<String>>(0)).ok().flatten();
    language(s, get("general_language"));
    scheme(s, get("general_theme"), "system");
    zoom(s, get("general_ui_scale").and_then(|v| v.trim().parse::<f64>().ok()).map(|v| v / 100.0));
}

/// Fairy's Secret Folder's backup: `keys.language` and `keys.uiScale` ("125"), its window storage's text.
pub(super) fn fairy(s: &mut Source, keys: &Value) {
    language(s, text(keys, &["language"]));
    zoom(s, number(get(keys, "uiScale")).map(|v| v / 100.0));
}

/// Hestia: `%APPDATA%\Hestia\hestia.toml`, its settings before the first table: `language` ("ChineseSimplified"),
/// `interface_zoom`, `mod_install_state` ("Disabled": a new mod comes in off). Its profiles are copies of the whole Mods
/// folder. Only for a game with mods Hestia knows: it keeps a folder in each.
pub(super) fn hestia(env: &Env) -> Vec<Source> {
    let Some(file) = env.roaming.as_ref().map(|r| r.join("Hestia").join("hestia.toml")) else { return Vec::new() };
    if !fs::metadata(&file).is_ok_and(|m| m.is_file() && m.len() <= MAX_JSON) { return Vec::new(); }
    let inside = library::mod_dirs(&env.mods).into_iter().filter(|(d, _)| d.join("\u{2B22}HESTIA").is_dir() || d.parent().is_some_and(|p| p.join("\u{2B22}HESTIA").is_dir())).count() as u32;
    let Some(toml) = fs::read(&file).ok().map(|b| crate::ini::decode(&b)).filter(|_| inside > 0) else { return Vec::new() };
    let top = |k: &str| toml.lines().map(str::trim).take_while(|l| !l.starts_with('[')).filter_map(|l| l.split_once('='))
        .find(|(n, _)| n.trim() == k).map(|(_, v)| v.trim().trim_matches('"').to_string());
    let mut s = Source::new("hestia", "Hestia", &["hestia.exe", "Hestia.exe"], &file);
    s.inside = inside;
    language(&mut s, top("language"));
    zoom(&mut s, top("interface_zoom").and_then(|z| z.parse().ok()));
    if top("mod_install_state").as_deref() == Some("Disabled") { new_off(&mut s); }
    if toml.contains("[[profiles_by_game.") { s.left.push("profileCopies"); }
    vec![s]
}

fn new_off(s: &mut Source) { s.takes.push(Take::Key("newOff", "mods.enableNew".into(), "0".into())); }

/// Silver Palace Mod Manager: `data\config.json` {nsfw: "show" or "hide", single_per_slot and auto_activate: on to start with}.
pub(super) fn spmm(s: &mut Source, data: &Path, game: &str) {
    let cfg = read_json(&data.join("config.json")).unwrap_or_default();
    hide_adult(s, text(&cfg, &["nsfw"]).as_deref() == Some("hide"));
    if get(&cfg, "auto_activate") == Some(&Value::Bool(false)) { new_off(s); }
    if get(&cfg, "single_per_slot") == Some(&Value::Bool(false)) { s.takes.push(Take::Key("keepBoth", format!("{game}.oneSkin"), "0".into())); }
}

/// The settings Aurora Launcher has for a game: `%APPDATA%\Aurora\UserData\config.json`, `games.<id>`, over the ones for
/// every game beside `games`. Before it knew more than Neverness to Everness, that game's were there too.
pub(super) fn aurora_config(roaming: Option<&Path>, game: &str) -> Option<(PathBuf, Value, Value)> {
    let file = roaming?.join("Aurora").join("UserData").join("config.json");
    let all = read_json(&file).filter(Value::is_object)?;
    let mut own = get(&all, "games").and_then(|g| get(g, game)).and_then(Value::as_object).cloned().unwrap_or_default();
    if game == "nte" { for (k, v) in all.as_object().into_iter().flatten().filter(|(k, _)| *k != "games") { own.entry(k.clone()).or_insert_with(|| v.clone()); } }
    Some((file, all, Value::Object(own)))
}

/// Aurora Launcher (`aurora_config`): `language`, `ui_scaling`, and per game `mod_notes` and `mod_display_names`
/// ({<the mod's folder>: text}), `launch_args` (words of its own that it writes into the game's Engine.ini, not arguments
/// of the game) and `linux_epic_launcher`. ReShade's and OptiScaler's settings lie in its own folder
/// (`Bin\<id>\Addons\<name>`, before that `Bin\Addons\<name>`), found from `app_location`, its exe.
pub(super) fn aurora(s: &mut Source, env: &Env, mods: &Path) {
    let Some((_, all, own)) = aurora_config(env.roaming.as_deref(), &env.game) else { return };
    language(s, text(&all, &["language"]));
    zoom(s, number(get(&all, "ui_scaling")));
    let root = pkey(mods);
    let mut typed: HashMap<String, Meta> = HashMap::new();
    for (key, name) in [("mod_display_names", true), ("mod_notes", false)] {
        for (at, v) in get(&own, key).and_then(Value::as_object).into_iter().flatten().take(20_000) {
            let Some(v) = v.as_str().map(str::trim).filter(|v| !v.is_empty() && under(&pkey(Path::new(at)), &root)) else { continue };
            let m = typed.entry(at.clone()).or_insert_with(|| Meta { own: true, ..Default::default() });
            if name { m.name = Some(v.chars().take(200).collect()); } else { m.notes = Some(v.chars().take(2000).collect()); }
        }
    }
    s.meta.extend(typed.into_iter().map(|(at, m)| (vec![Ref::Path(at.into())], m)));
    if cfg!(not(windows)) {
        if let Some(v) = text(&own, &["linux_epic_launcher"]).filter(|v| v == "epic" || v == "heroic") { s.takes.push(Take::Key("epicVia", format!("{}.epicVia", env.game), v)); }
    }
    if let Some(home) = text(&all, &["app_location"]).as_deref().and_then(here).and_then(|p| p.parent().map(Path::to_path_buf)) {
        let bin = home.join("Bin");
        let addon = |name: &str| [bin.join(&env.game).join("Addons").join(name), bin.join("Addons").join(name)];
        let looks = looks_in(&addon("ReShade"), &[]);
        if !looks.is_empty() { s.takes.push(Take::Looks(looks)); }
        if let Some(f) = addon("OptiScaler").into_iter().map(|d| d.join("OptiScaler.ini")).find(|f| f.is_file()) { s.takes.push(Take::Scaler(f)); }
    }
    if filled_in(get(&own, "launch_args")) { s.left.push("launchWords"); }
    if filled_in(get(&own, "screenshot_favorites")) { s.left.push("screenshots"); }
}

/// The presets Silverium brings itself, which it writes anew at each start.
const SILVERIUM_LOOKS: &[&str] = &[
    "warm_rose_glow.ini", "victorian_gold_clarity.ini", "neural_sunset_relight.ini", "pure_native_sharpness.ini", "vibrant_anime_pop.ini", "silvernia_noir.ini",
    "porcelain_portrait.ini", "emerald_gaslight_cinema.ini",
];

/// Silverium: `config.json` {language, nsfwMode, customLaunchArgs (for what `preferredLaunchTarget` starts, XXMI Launcher
/// too), customCharacters, appliedUe5Tweaks, graphics {optiscalerEnabled, reshadeEnabled}}, `library-db.json` {mods:
/// [{id, name, sourcePath, characterId, favorite, tags, author, gbModId, thumbnailUrl, notes}], presets: [{name,
/// description, enabledModIds}]}, and the player's ReShade presets in `Runtime\Graphics\presets`.
pub(super) fn silverium(s: &mut Source, home: &Path) {
    let cfg = read_json(&home.join("config.json")).unwrap_or_default();
    language(s, text(&cfg, &["language"]));
    hide_adult(s, text(&cfg, &["nsfwMode"]).as_deref() == Some("hide"));
    // XXMI Launcher's own arguments mean nothing to the game
    let a = text(&cfg, &["customLaunchArgs"]).filter(|a| text(&cfg, &["preferredLaunchTarget"]).as_deref() != Some("xxmi") && !a.to_lowercase().contains("--xxmi"));
    args(s, a);
    let looks = looks_in(&[home.join("Runtime").join("Graphics").join("presets")], SILVERIUM_LOOKS);
    if !looks.is_empty() { s.takes.push(Take::Looks(looks)); }
    let graphics = get(&cfg, "graphics").cloned().unwrap_or_default();
    if ["optiscalerEnabled", "reshadeEnabled"].iter().any(|k| get(&graphics, k) == Some(&Value::Bool(true))) { s.left.push("graphics"); }
    if filled_in(get(&cfg, "appliedUe5Tweaks")) { s.left.push("tweaks"); }
    if filled_in(get(&cfg, "customCharacters")) { s.left.push("ownCharacters"); }

    let db = read_json(&home.join("library-db.json")).unwrap_or_default();
    for m in get(&db, "mods").and_then(Value::as_array).into_iter().flatten().take(20_000) {
        let Some(at) = text(m, &["sourcePath"]).as_deref().and_then(here) else { continue };
        if let Some(id) = text(m, &["id"]) { s.ids.insert(id.to_lowercase(), at.clone()); }
        s.meta.push((vec![Ref::Path(at.clone())], Meta {
            // it writes "Unknown" and the folder's name by itself; the notes are the player's
            name: text(m, &["name"]), notes: text(m, &["notes"]).map(|n| n.chars().take(2000).collect()), tags: strings(get(m, "tags")).into_iter().take(20).collect(),
            author: text(m, &["author"]).filter(|a| !a.eq_ignore_ascii_case("unknown")), gb_id: text(m, &["gbModId"]).and_then(|n| n.parse().ok()).filter(|n| *n > 0),
            favorite: get(m, "favorite") == Some(&Value::Bool(true)),
            character: text(m, &["characterId"]).filter(|c| c != "unassigned" && !["npcs-", "weapons-", "system-"].iter().any(|p| c.starts_with(p))).map(|c| spaced(&c)),
            ..Default::default()
        }));
        if let Some(o) = s.outside.iter_mut().find(|o| o.preview.is_none() && pkey(&o.dir) == pkey(&at)) { o.preview = text(m, &["thumbnailUrl"]).as_deref().and_then(media).filter(|p| p.starts_with(home)); }
    }
    for p in get(&db, "presets").and_then(Value::as_array).into_iter().flatten().take(500) {
        let Some(name) = text(p, &["name"]) else { continue };
        s.presets.push(Preset {
            name, about: text(p, &["description"]).map(|d| d.chars().take(500).collect()),
            entries: strings(get(p, "enabledModIds")).into_iter().map(|id| Entry { refs: vec![Ref::Id(id)], ..Default::default() }).collect(), ..Default::default()
        });
    }
}

/// Silverium's address for a file on this PC: `silverium-media://local/C:/Users/...` with %20 for a space.
fn media(url: &str) -> Option<PathBuf> {
    let raw = url.strip_prefix("silverium-media://local/")?.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < raw.len() {
        let two = raw.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        match (raw[i], two) { (b'%', Some(b)) => { out.push(b); i += 3; } (b, _) => { out.push(b); i += 1; } }
    }
    let p = here(&String::from_utf8(out).ok()?)?;
    (!p.components().any(|c| c == std::path::Component::ParentDir)).then_some(p)
}

/// The game folders the player told Aurora Launcher and Silverium (`gameClientExePath`), for a game gachamod didn't find
/// by itself (games.rs `discover`).
pub fn game_folders(game: &str) -> Vec<PathBuf> { folders_told(profile_dir("APPDATA").as_deref(), game) }

pub(super) fn folders_told(roaming: Option<&Path>, game: &str) -> Vec<PathBuf> {
    let aurora = aurora_config(roaming, game).and_then(|(_, _, own)| text(&own, &["game_path"]));
    let silverium = roaming.filter(|_| game == "sp").and_then(|r| read_json(&r.join("Silverium").join("config.json"))).and_then(|c| text(&c, &["gameClientExePath"]));
    let exe = silverium.as_deref().and_then(here).and_then(|p| p.parent().map(Path::to_path_buf));
    aurora.as_deref().and_then(here).into_iter().chain(exe).filter(|p| p.is_dir()).collect()
}
