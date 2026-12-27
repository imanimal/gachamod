//! Reports written for an AI reader, not a person: one JSON file per report in `<data>/reports/`, named
//! `<UTC time>-<kind>.json` so the newest sorts last (`list` gives newest first), with the person's screenshot beside
//! it as `<same name>.jpg`. Owner: SYSTEM area (testing; docs/telemetry.md, "Reports").
//!
//! Every report has one shape whatever made it (the feedback form, a crash, the window's error screen, the Testing
//! page): a one-line `summary`, `kind`, the app and PC, where the person was, `steps` (the window's last 50 actions,
//! timed), errors with stacks, the end of gachamod.log (500 lines) and of the mod loader's log, saved settings,
//! library counts, and the person's words untouched. A crash in Rust has no window or database to ask, so it carries
//! the parts that don't need them. Feedback goes to PostHog with the whole report (telemetry.rs);
//! scripts/reports.mjs prints the files and the PostHog events in this shape.

use crate::db::Db;
use crate::error::{Error, Result};
use crate::gb_account::GbUser;
use crate::logs;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

/// Bumped when a field changes meaning, so a reader knows which shape it has.
pub const SCHEMA: u32 = 1;
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Lines of gachamod.log in a report.
const LOG_LINES: usize = 500;
/// Lines of the mod loader's log (d3d11_log.txt).
const LOADER_LINES: usize = 120;
const STEPS: usize = 50;
/// Reports kept; older ones go when a new one is written.
const KEEP: usize = 300;

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Report {
    /// One line: kind, game and page, then the person's first words or the first error.
    pub summary: String,
    /// "feedback", "crash" (a Rust panic, a run that didn't quit, a rendering problem), "ui-error" (the window's code
    /// failed) or "testing" (the Testing page's checklist).
    pub kind: String,
    pub schema: u32,
    /// The file name without `.json`.
    pub id: String,
    /// RFC 3339, UTC.
    pub time: String,
    /// The person's own words, as typed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
    /// version, build, os, arch, elevated, sandbox, lang, window.
    pub app: Value,
    /// game, route.
    pub place: Value,
    /// [{ at, what }], oldest first.
    pub steps: Vec<Value>,
    /// [{ at, source, message, stack? }].
    pub errors: Vec<Value>,
    /// Every saved setting except secrets, `key: value`.
    pub settings: Value,
    /// Per game: mods, on, loader, folders found.
    pub library: Value,
    /// gachamod, loader, render: the ends of the logs, with the user's folder and name taken out.
    pub logs: Value,
    /// What only this kind has (the Testing page's checklist).
    #[serde(skip_serializing_if = "Value::is_null")]
    pub extra: Value,
    /// The screenshot's file name beside the report.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub screenshot: Option<String>,
}

/// What the window knows (lib/feedback.ts `reportContext`).
#[derive(Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Context {
    pub route: Value,
    pub game: Option<String>,
    pub lang: Option<String>,
    /// Size, zoom, theme, density.
    pub window: Value,
    pub steps: Vec<Value>,
    pub errors: Vec<Value>,
}

/// `<data>/reports`, beside `logs`.
pub fn dir() -> Option<PathBuf> { logs::dir().and_then(|d| d.parent().map(|p| p.join("reports"))) }

fn cut(s: &str, max: usize) -> String {
    if s.len() <= max { return s.to_string(); }
    let mut end = max;
    while !s.is_char_boundary(end) { end -= 1; }
    format!("{}…", &s[..end])
}

fn last_lines(text: &str, n: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(n)..].join("\n")
}

/// The Windows name, version and build, e.g. "Windows 11 Home 24H2 (build 26100.2605)".
fn os() -> String {
    #[cfg(windows)]
    {
        use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};
        if let Ok(k) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion") {
            let text = |n: &str| k.get_value::<String, _>(n).unwrap_or_default();
            let build: u32 = text("CurrentBuild").parse().unwrap_or(0);
            let name = text("ProductName");
            let name = if build >= 22000 { name.replace("Windows 10", "Windows 11") } else { name };
            let ubr: u32 = k.get_value("UBR").unwrap_or(0);
            return format!("{name} {} (build {build}.{ubr})", text("DisplayVersion"));
        }
    }
    std::env::consts::OS.to_string()
}

/// A setting that never goes in a report.
fn secret(key: &str) -> bool {
    let k = key.to_ascii_lowercase();
    // who the player is: the GameBanana account, the old player card, and the id usage counts carry
    ["token", "secret", "password", "apikey", "api_key", "cookie", "session", "contact", "email", "account.gb", "telemetry.id", "votes.id"].iter().any(|w| k.contains(w))
        || k == "player"
}

fn settings(db: &Db) -> Value {
    let mut out = Map::new();
    if let Ok(mut st) = db.conn.prepare("SELECT key, value FROM settings ORDER BY key") {
        if let Ok(rows) = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))) {
            for (k, v) in rows.flatten().filter(|(k, _)| !secret(k)).take(400) { out.insert(k, json!(cut(&logs::scrub(&v), 300))); }
        }
    }
    Value::Object(out)
}

fn library(db: &Db) -> Value {
    let mut out = Map::new();
    for g in crate::games::list(db).unwrap_or_default().into_iter().filter(|g| g.installed || g.mod_count > 0 || g.importer_dir.is_some()) {
        out.insert(g.id.to_string(), json!({
            "mods": g.mod_count, "on": g.enabled_count, "shown": g.shown, "running": g.running,
            "viaXxmi": g.via_xxmi, "loader": g.importer, "loaderVersion": g.importer_version,
            "gameFolder": g.game_dir.is_some(), "modsFolder": g.mods_dir.as_deref().map(logs::scrub), "modsMissing": g.mods_missing,
        }));
    }
    Value::Object(out)
}

/// Crash files from the last day, newest first, as errors.
fn crash_errors() -> Vec<Value> {
    let Some(dir) = logs::dir() else { return Vec::new() };
    let day_ago = chrono::Utc::now() - chrono::Duration::days(1);
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("crash-") && n.ends_with(".json"))).collect();
    files.sort();
    files.into_iter().rev().take(5).filter_map(|p| serde_json::from_slice::<logs::Crash>(&std::fs::read(p).ok()?).ok())
        .filter(|c| chrono::DateTime::parse_from_rfc3339(&c.time).is_ok_and(|t| t > day_ago))
        .map(|c| json!({ "at": c.time, "source": format!("crash file ({})", c.kind), "message": logs::scrub(&c.message), "where": logs::scrub(&c.at), "stack": cut(&logs::scrub(&c.stack), 8000) }))
        .collect()
}

fn summary(kind: &str, place: &str, words: Option<&str>, errors: &[Value]) -> String {
    let first = words.map(str::trim).filter(|w| !w.is_empty()).map(|w| w.lines().next().unwrap_or_default().to_string())
        .or_else(|| errors.first().and_then(|e| e["message"].as_str()).map(|m| m.lines().next().unwrap_or_default().to_string()))
        .unwrap_or_else(|| "no words, no errors".into());
    let errs = if errors.is_empty() { String::new() } else { format!(" [{} error{}]", errors.len(), if errors.len() == 1 { "" } else { "s" }) };
    format!("{kind} {VERSION} on {place}: {}{errs}", cut(&first, 120))
}

/// A step or an error the window noted, without the user's folder and name: calls carry the paths they were given.
fn scrubbed(mut v: Value) -> Value {
    for s in v.as_object_mut().into_iter().flat_map(|o| o.values_mut()) { if let Value::String(t) = s { *t = logs::scrub(t); } }
    v
}

/// `logs::scrub` on every text in it.
pub(crate) fn scrubbed_all(v: &Value) -> Value {
    match v {
        Value::String(s) => json!(logs::scrub(s)),
        Value::Array(a) => a.iter().map(scrubbed_all).collect(),
        Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), scrubbed_all(x))).collect()),
        other => other.clone(),
    }
}

/// The player's own GameBanana name and member id taken out: a click on the account card has the name, their page's route
/// the id. Not a name of one or two letters or a very short id, which every other text holds.
fn without_me(v: &mut Value, me: &GbUser) {
    match v {
        Value::String(s) => {
            if me.id >= 10_000 { *s = s.replace(&me.id.to_string(), "<member>"); }
            if me.name.chars().count() >= 3 { *s = s.replace(&me.name, "<member>"); }
        }
        Value::Number(n) if n.as_u64() == Some(me.id) => *v = json!("<member>"),
        Value::Array(a) => a.iter_mut().for_each(|x| without_me(x, me)),
        Value::Object(o) => o.values_mut().for_each(|x| without_me(x, me)),
        _ => {}
    }
}

/// A report. `db` is None where it can't be had (a panic). The words are kept as typed.
pub fn build(db: Option<&Db>, kind: &str, words: Option<&str>, ctx: Context, extra: Value) -> Report {
    let now = chrono::Utc::now();
    let game = ctx.game.clone().filter(|g| !g.is_empty());
    // every account that is signed in here
    let me: Vec<GbUser> = db.map(|d| d.setting_json::<GbUser>("account.gbUser").ok().flatten().into_iter().chain(crate::gb_account::kept(d).into_iter().map(|k| k.user)).collect()).unwrap_or_default();
    let clean = |v: Value| { let mut v = scrubbed(v); for me in &me { without_me(&mut v, me); } v };
    let mut errors: Vec<Value> = ctx.errors.into_iter().rev().take(20).collect::<Vec<_>>().into_iter().rev().map(clean).collect();
    errors.extend(crash_errors());
    let steps: Vec<Value> = ctx.steps.iter().skip(ctx.steps.len().saturating_sub(STEPS)).cloned().map(clean).collect();
    let mut logs_part = Map::new();
    logs_part.insert("gachamod".into(), json!(logs::scrub(&last_lines(&logs::tail(400_000), LOG_LINES))));
    if let (Some(db), Some(g)) = (db, game.as_deref()) {
        if let Ok(t) = crate::devtools::log_tail(db, g, LOADER_LINES) { if !t.trim().is_empty() { logs_part.insert("loader".into(), json!(logs::scrub(&t))); } }
    }
    let render = crate::render_log::for_feedback(20_000);
    if !render.trim().is_empty() { logs_part.insert("render".into(), json!(logs::scrub(&render))); }
    let view = ctx.route.get("view").and_then(Value::as_str).unwrap_or("none");
    let place = format!("{}/{view}", game.as_deref().unwrap_or("no game"));
    let words = words.map(str::to_string).filter(|w| !w.trim().is_empty());
    Report {
        summary: summary(kind, &place, words.as_deref(), &errors),
        kind: kind.into(),
        schema: SCHEMA,
        id: format!("{}-{kind}", now.format("%Y%m%d-%H%M%S-%3f")),
        time: now.to_rfc3339(),
        words,
        app: json!({
            "version": VERSION, "build": if cfg!(debug_assertions) { "debug" } else { "release" }, "os": os(), "arch": std::env::consts::ARCH,
            "elevated": crate::devtools::self_elevated(), "sandbox": crate::sandbox::root().map(|p| logs::scrub(&p.to_string_lossy())),
            "lang": ctx.lang, "window": clean(ctx.window),
        }),
        place: json!({ "game": game, "route": clean(ctx.route) }),
        steps,
        errors,
        settings: db.map(settings).unwrap_or(Value::Null),
        library: db.map(library).unwrap_or(Value::Null),
        logs: clean(Value::Object(logs_part)),
        extra,
        screenshot: None,
    }
}

/// A report with only what the person chose to send in `extra` and their words: no steps, logs, settings or library.
pub fn bare(kind: &str, words: Option<&str>, game: Option<String>, lang: Option<String>, extra: Value) -> Report {
    let mut r = build(None, kind, words, Context { game, lang, ..Default::default() }, extra);
    (r.steps, r.errors, r.logs) = (vec![], vec![], Value::Null);
    r.summary = summary(kind, r.place["game"].as_str().unwrap_or("no game"), r.words.as_deref(), &[]);
    r
}

/// Write the report (and the screenshot, JPEG or PNG bytes) to `<data>/reports/`. Returns the report's file.
pub fn save(r: &mut Report, screenshot: Option<&[u8]>) -> Result<PathBuf> {
    let dir = dir().ok_or_else(|| Error::Invalid("The reports folder isn't set up yet".into()))?;
    save_in(&dir, r, screenshot)
}

pub fn save_in(dir: &Path, r: &mut Report, screenshot: Option<&[u8]>) -> Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    if let Some(b) = screenshot.filter(|b| !b.is_empty()) {
        let ext = if b.starts_with(&[0x89, b'P', b'N', b'G']) { "png" } else { "jpg" };
        let name = format!("{}.{ext}", r.id);
        std::fs::write(dir.join(&name), b)?;
        r.screenshot = Some(name);
    }
    let path = dir.join(format!("{}.json", r.id));
    std::fs::write(&path, serde_json::to_string_pretty(r).map_err(|e| Error::Invalid(e.to_string()))?)?;
    prune(dir);
    Ok(path)
}

fn report_files(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
    v.sort();
    v
}

fn prune(dir: &Path) {
    let files = report_files(dir);
    for p in &files[..files.len().saturating_sub(KEEP)] {
        let _ = std::fs::remove_file(p);
        for ext in ["jpg", "png"] { let _ = std::fs::remove_file(p.with_extension(ext)); }
    }
}

/// The newest `n` reports in `dir`, newest first, with their files.
pub fn list_in(dir: &Path, n: usize) -> Vec<(PathBuf, Report)> {
    report_files(dir).into_iter().rev().take(n)
        .filter_map(|p| { let r = serde_json::from_slice::<Report>(&std::fs::read(&p).ok()?).ok()?; Some((p, r)) }).collect()
}

pub fn list(n: usize) -> Vec<(PathBuf, Report)> { dir().map(|d| list_in(&d, n)).unwrap_or_default() }

/// A crash from `logs::save_crash`, as a report. No window or database to ask.
pub fn from_crash(c: &logs::Crash) {
    let mut r = build(None, "crash", None, Context::default(), json!({ "crashKind": c.kind }));
    // the crash itself is the first error, whatever crash files came before it
    let me = json!({ "at": c.time, "source": format!("crash ({})", c.kind), "message": logs::scrub(&c.message), "where": logs::scrub(&c.at), "stack": cut(&logs::scrub(&c.stack), 16_000) });
    r.errors.retain(|e| e["message"] != me["message"] || e["at"] != me["at"]);
    r.errors.insert(0, me);
    r.summary = summary("crash", &format!("{} crash", c.kind), None, &r.errors);
    let _ = save(&mut r, None);
}

/// The report as PostHog event properties: the fields PostHog's own lists show (`kind`, `summary`, `message`, `game`,
/// `screen`) and the whole report under `report`.
pub fn posthog_props(r: &Report, screenshot_b64: Option<&str>) -> Map<String, Value> {
    let mut p = Map::new();
    p.insert("kind".into(), json!(r.kind));
    p.insert("summary".into(), json!(r.summary));
    if let Some(w) = &r.words { p.insert("message".into(), json!(cut(w.trim(), 8000))); }
    if let Some(g) = r.place["game"].as_str() { p.insert("game".into(), json!(g)); }
    if let Some(v) = r.place["route"]["view"].as_str() { p.insert("screen".into(), json!(v)); }
    p.insert("report".into(), serde_json::to_value(r).unwrap_or(Value::Null));
    if let Some(s) = screenshot_b64.filter(|s| s.len() <= 600_000) { p.insert("screenshot_jpeg_base64".into(), json!(s)); }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp() -> PathBuf {
        let d = std::env::temp_dir().join(format!("gachamod-reports-{}", crate::library::new_id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn ctx() -> Context {
        let steps: Vec<Value> = (0..80).map(|i| json!({ "at": format!("12:00:{i:02}"), "what": format!("click {i}") })).collect();
        Context { route: json!({ "view": "library", "tab": "roster" }), game: Some("zzz".into()), lang: Some("en".into()), window: Value::Null, steps,
            errors: vec![json!({ "at": "12:01:00", "source": "call", "message": "mods_set_enabled failed: The Mods folder is gone\nmore" })] }
    }

    #[test]
    fn a_report_keeps_the_words_the_last_50_steps_and_no_secrets() {
        let db = Db::memory().unwrap();
        db.set_setting("ui.theme", "zzz").unwrap();
        db.set_setting("gb.session", "abc").unwrap();
        db.set_setting("ai.apiKey.claude", "sk-x").unwrap();
        for k in ["account.gbUser", "player", "telemetry.id"] { db.set_setting(k, "me").unwrap(); }
        let words = "  The skin tab didn't switch.\nSecond line  ";
        let r = build(Some(&db), "feedback", Some(words), ctx(), Value::Null);
        assert_eq!(r.words.as_deref(), Some(words), "the person's words are untouched");
        assert_eq!(r.steps.len(), 50);
        assert_eq!(r.steps[0]["what"], json!("click 30"));
        assert!(r.summary.starts_with(&format!("feedback {VERSION} on zzz/library: The skin tab didn't switch.")), "{}", r.summary);
        assert!(r.summary.ends_with("[1 error]"), "{}", r.summary);
        assert_eq!(r.settings["ui.theme"], json!("zzz"));
        for k in ["gb.session", "ai.apiKey.claude", "account.gbUser", "player", "telemetry.id"] { assert!(r.settings.get(k).is_none(), "{k}"); }
        assert_eq!(r.place["route"]["tab"], json!("roster"));
        assert_eq!(r.kind, "feedback");
    }

    #[test]
    fn steps_and_errors_lose_the_user_folder() {
        let home = std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default();
        if home.len() <= 3 { return; }
        // a call's arguments come as JSON, each backslash doubled
        let what = format!("call install_local {} ok 12ms", json!({ "path": format!("{home}/a.zip") }));
        let c = Context { steps: vec![json!({ "at": "12:00:00", "what": what })],
            errors: vec![json!({ "at": "12:00:01", "source": "call", "message": format!("{home} is gone"), "stack": format!("at {home}") })], ..Context::default() };
        let r = build(None, "feedback", None, c, Value::Null);
        assert_eq!(r.steps[0]["what"], json!("call install_local {\"path\":\"%USERPROFILE%/a.zip\"} ok 12ms"));
        assert_eq!((&r.errors[0]["message"], &r.errors[0]["stack"]), (&json!("%USERPROFILE% is gone"), &json!("at %USERPROFILE%")));
    }

    #[test]
    fn a_report_doesnt_say_who_the_player_is_on_gamebanana() {
        let db = Db::memory().unwrap();
        db.set_setting_json("account.gbUser", &GbUser { id: 1234567, name: "Alexis".into(), avatar: None }).unwrap();
        let c = Context { route: json!({ "view": "browse", "user": 1234567, "search": "gachamod://rdl/7654321/s3cret" }), window: json!({ "width": 1280, "dialog": "Signed in as Alexis" }),
            steps: vec![json!({ "at": "12:00:00", "what": "click button \"Alexis\"" }), json!({ "at": "12:00:01", "what": "page {\"view\":\"browse\",\"user\":1234567}" })],
            errors: vec![json!({ "at": "12:00:02", "source": "window", "message": "no page for 1234567" })], ..Context::default() };
        let r = serde_json::to_string(&build(Some(&db), "feedback", Some("words"), c, Value::Null)).unwrap();
        for no in ["1234567", "Alexis", "7654321", "s3cret"] { assert!(!r.contains(no), "{no} in {r}"); }
        assert!(r.contains("\"width\":1280") && r.contains("no page for <member>"), "{r}");
    }

    #[test]
    fn reports_are_saved_newest_first_with_their_screenshot() {
        let dir = temp();
        let mut a = build(None, "feedback", Some("first"), Context::default(), Value::Null);
        a.id = "20261221-100000-000-feedback".into();
        save_in(&dir, &mut a, Some(&[0xFF, 0xD8, 0xFF, 0xE0])).unwrap();
        let mut b = build(None, "testing", None, Context::default(), json!({ "checklist": [] }));
        b.id = "20261221-110000-000-testing".into();
        save_in(&dir, &mut b, None).unwrap();
        let got = list_in(&dir, 10);
        assert_eq!(got.iter().map(|(_, r)| r.kind.as_str()).collect::<Vec<_>>(), vec!["testing", "feedback"]);
        assert_eq!(got[1].1.screenshot.as_deref(), Some("20261221-100000-000-feedback.jpg"));
        assert!(dir.join("20261221-100000-000-feedback.jpg").is_file());
        assert_eq!(got[0].1.summary, format!("testing {VERSION} on no game/none: no words, no errors"));
        let props = posthog_props(&got[1].1, Some("AAAA"));
        assert_eq!(props["message"], json!("first"));
        assert_eq!(props["report"]["kind"], json!("feedback"));
        assert_eq!(props["screenshot_jpeg_base64"], json!("AAAA"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
