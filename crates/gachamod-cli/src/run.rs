//! The program itself: read what was typed, ask gachamod, print the answer. Answers go to stdout, everything else to stderr.
use crate::args::{self, Typed};
use crate::connect::{self, No, AS_ADMIN};
use crate::protocol::{address, Ask, Say, VERSION};
use crate::{path, texts};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;

/// Exit codes, which the guide and docs/cli.md tell people about.
const FAILED: u8 = 1;
const WRITTEN_WRONG: u8 = 2;
/// It needs a yes or a choice first; nothing was changed.
const ASKS: u8 = 3;
const NOT_REACHED: u8 = 4;

/// Test copies of gachamod (gacha-core sandbox.rs): the folder in this variable or option.
const SANDBOX: &str = "GACHAMOD_SANDBOX";
const SANDBOX_ARG: &str = "--sandbox=";

pub fn main() -> ExitCode { main_with(std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect()) }

/// With the words after the program's name (an AppImage passes what comes after "cli").
pub fn main_with(mut typed: Vec<String>) -> ExitCode {
    if let Some(i) = typed.iter().position(|a| a.starts_with(SANDBOX_ARG)) {
        // gachamod reads the variable too, when this starts it
        std::env::set_var(SANDBOX, typed.remove(i).trim_start_matches(SANDBOX_ARG));
    }
    let as_json = typed.iter().any(|a| a.eq_ignore_ascii_case("--json"));
    match args::read(&typed) {
        Err(e) => fail(as_json, "arguments", &e, Value::Null, WRITTEN_WRONG),
        Ok(Typed::Help(word)) if word.is_empty() => say(texts::HELP),
        Ok(Typed::Help(word)) => match args::help_for(&word) { Some(t) => say(&t), None => fail(as_json, "arguments", &format!("I don't know \"{word}\". gachamod-cli help lists what there is"), Value::Null, WRITTEN_WRONG) },
        Ok(Typed::Guide) => say(&texts::guide(&here())),
        Ok(Typed::Version) => say(&format!("gachamod-cli {}", env!("CARGO_PKG_VERSION"))),
        Ok(Typed::Path(on)) => on_path(as_json, on),
        Ok(Typed::Ask { verb, args, mut opts, json, start }) => {
            let args = match ready(verb, args, &mut opts) { Ok(a) => a, Err(e) => return fail(json, "arguments", &e, Value::Null, WRITTEN_WRONG) };
            ask(Ask { v: VERSION, verb: verb.into(), args, opts }, json, start)
        }
    }
}

/// How to run this program, for the guide.
fn here() -> String {
    #[cfg(not(windows))]
    if let Ok(p) = std::env::var("APPIMAGE") { return format!("\"{p}\" cli"); }
    std::env::current_exe().map_or_else(|_| "gachamod-cli".into(), |p| format!("\"{}\"", p.display()))
}

/// What only this side can know is worked out before it goes over: files by their full path (gachamod runs in another
/// folder), and what comes from stdin.
fn ready(verb: &str, args: Vec<String>, opts: &mut serde_json::Map<String, Value>) -> Result<Vec<String>, String> {
    match verb {
        "install" => Ok(args.into_iter().map(|a| match std::fs::metadata(&a).is_ok().then(|| std::path::absolute(&a)) { Some(Ok(p)) => p.to_string_lossy().into_owned(), _ => a }).collect()),
        "call" => {
            let with = args::call_args(&args[1..], || { let mut t = String::new(); std::io::stdin().read_to_string(&mut t).map(|_| t) })?;
            opts.insert("with".into(), with);
            Ok(vec![args[0].clone()])
        }
        _ => Ok(args),
    }
}

fn ask(ask: Ask, json: bool, start: bool) -> ExitCode {
    let sandbox = std::env::var_os(SANDBOX).filter(|v| !v.is_empty()).map(PathBuf::from);
    let at = match address(sandbox.as_deref()) { Ok(a) => a, Err(e) => return fail(json, "not_reached", &format!("Couldn't tell where gachamod listens: {e}"), Value::Null, NOT_REACHED) };
    let mut code = ExitCode::from(FAILED);
    let done = connect::ask(&at, start, &ask, |s| match s {
        Say::Note { text } => note(&text),
        Say::Done { text, data } => { code = say(&if json { answered(&text, data) } else { text }); }
        Say::Failed { text, why, data } => { code = fail(json, &why, &text, data, match why.as_str() { "ask" | "several" => ASKS, "arguments" => WRITTEN_WRONG, _ => FAILED }); }
    });
    match done {
        Ok(()) => code,
        Err(No::Admin) => fail(json, "admin", AS_ADMIN, Value::Null, NOT_REACHED),
        Err(No::Text(t)) => fail(json, "not_reached", &t, Value::Null, NOT_REACHED),
    }
}

/// The words only when there's nothing else: the data says the same, and a chatbot reads all of it.
fn answered(text: &str, data: Value) -> String { if data.is_null() { json!({ "ok": true, "text": text }) } else { json!({ "ok": true, "data": data }) }.to_string() }

fn on_path(json: bool, on: Option<bool>) -> ExitCode {
    let dir = match std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)) { Some(d) => d, None => return fail(json, "failed", "Couldn't tell where gachamod-cli is", Value::Null, FAILED) };
    let text = match on.map(|on| (on, path::set(&dir, on))) {
        None => (if path::is_on(&dir) { "gachamod-cli works in every terminal" } else { "gachamod-cli only works with its full path. gachamod-cli path on changes that" }).to_string(),
        Some((_, Err(e))) => return fail(json, "failed", &format!("Couldn't change your PATH: {e}"), Value::Null, FAILED),
        Some((true, Ok(true))) => "gachamod-cli works in every terminal you open from now on".into(),
        Some((true, Ok(false))) => "gachamod-cli is on your PATH already".into(),
        Some((false, Ok(true))) => "Took gachamod-cli off your PATH".into(),
        Some((false, Ok(false))) => "gachamod-cli isn't on your PATH".into(),
    };
    if json { say(&answered(&text, json!({ "onPath": path::is_on(&dir), "folder": dir }))) } else { say(&text) }
}

/// Names of mods come from strangers: nothing in them moves the cursor, colours the terminal or writes over a line.
fn plain(text: &str) -> String {
    text.chars().filter(|c| matches!(c, '\n' | '\t') || !(c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))).collect()
}

// the pipe can be closed early (`| head`): that is no reason to stop with an error
fn say(text: &str) -> ExitCode {
    let _ = writeln!(std::io::stdout(), "{}", plain(text).trim_end());
    ExitCode::SUCCESS
}
fn note(text: &str) { let _ = writeln!(std::io::stderr(), "{}", plain(text)); }

fn fail(json: bool, why: &str, text: &str, data: Value, code: u8) -> ExitCode {
    if json { let _ = say(&json!({ "ok": false, "why": why, "error": text, "data": data }).to_string()); } else { note(text); }
    ExitCode::from(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_cant_write_on_the_terminal() {
        assert_eq!(plain("Ellen\u{1b}[2J \u{202e}Maid\r\u{9b}x\n\tok 艾莲"), "Ellen[2J Maidx\n\tok 艾莲");
    }

    #[test]
    fn files_go_over_with_their_full_path() {
        let here = std::env::current_dir().unwrap();
        let args = ready("install", vec!["Cargo.toml".into(), "527935".into(), "https://gamebanana.com/mods/1".into()], &mut Default::default()).unwrap();
        assert_eq!(args, vec![here.join("Cargo.toml").to_string_lossy().into_owned(), "527935".into(), "https://gamebanana.com/mods/1".into()]);
        let mut opts = Default::default();
        assert_eq!(ready("call", vec!["library_list".into(), "game=zzz".into()], &mut opts).unwrap(), vec!["library_list".to_string()]);
        assert_eq!(opts["with"], json!({ "game": "zzz" }));
    }
}
