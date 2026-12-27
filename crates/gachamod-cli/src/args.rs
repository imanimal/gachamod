//! What was typed, read into one thing to do. `COMMANDS` is the whole list; "help mods" prints from it too.
use serde_json::{Map, Value};

/// One thing gachamod-cli does. `words`: how many it takes after its name. `opts`: its own options, besides `EVERYWHERE`.
pub struct Command { pub verb: &'static str, pub words: (usize, usize), pub opts: &'static [&'static str], pub usage: &'static str, pub about: &'static str }

const MANY: usize = 200;
const fn c(verb: &'static str, words: (usize, usize), opts: &'static [&'static str], usage: &'static str, about: &'static str) -> Command { Command { verb, words, opts, usage, about } }

pub const COMMANDS: &[Command] = &[
    c("status", (0, 0), &[], "", "Your games, how many mods are on, downloads, and what needs you"),
    c("games list", (0, 0), &[], "", "Every game gachamod knows, and which one it's on"),
    c("games use", (1, 1), &[], "<game>", "Switch gachamod to a game"),
    c("mods list", (0, MANY), &["on", "off", "character"], "[words] [--on | --off] [--character <name>]", "The mods of a game with their ids"),
    c("mods show", (1, 1), &[], "<mod>", "One mod: where the files are, the toggles, the problems"),
    c("mods on", (1, MANY), &["with-others"], "<mod>... [--with-others]", "Turn mods on. A character's other skin goes off, unless --with-others"),
    c("mods off", (1, MANY), &[], "<mod>...", "Turn mods off"),
    c("mods remove", (1, MANY), &["yes"], "<mod>... --yes", "Remove mods. Without --yes it only says what would go"),
    c("mods move", (1, MANY), &["to"], "<mod>... --to <character>", "Put mods under another character"),
    c("mods rename", (2, 2), &[], "<mod> <new name>", "Give a mod another name"),
    c("search", (0, MANY), &["character", "sort", "page"], "[words] [--character <name>] [--sort <order>] [--page <n>]", "Find mods on GameBanana. Orders: relevance, ripe, newest, updated, popular, likes, views, week, month"),
    c("page", (1, 1), &[], "<link or id>", "A mod's GameBanana page: what it says, and the files"),
    c("install", (1, 20), &["file", "pick", "again", "no-wait"], "<link, id, archive, or folder>... [--file <id>] [--pick <1,3 | all>] [--again] [--no-wait]", "Install mods. --file takes one file of a page, --pick answers when a download has several parts"),
    c("downloads list", (0, 0), &[], "", "What downloads and what waits for you"),
    c("downloads pick", (2, 2), &["no-wait"], "<download> <1,3 | all>", "Answer a download that has several parts"),
    c("downloads cancel", (1, 1), &[], "<download>", "Stop a download"),
    c("downloads retry", (1, 1), &["no-wait"], "<download>", "Try a download again"),
    c("updates list", (0, 0), &[], "", "Mods with an update that gachamod knows of"),
    c("updates check", (0, 0), &[], "", "Ask GameBanana for updates now"),
    c("updates get", (0, MANY), &["all", "no-wait"], "<mod>... | --all", "Download updates"),
    c("toggles list", (1, 1), &[], "<mod>", "A mod's toggles and how they're set"),
    c("toggles set", (3, 3), &[], "<mod> <toggle> <value>", "Set one. The game has to be closed"),
    c("profiles list", (0, 0), &[], "", "A game's profiles"),
    c("profiles show", (1, 1), &[], "<profile>", "The mods in a profile"),
    c("profiles switch", (1, 1), &[], "<profile>", "Switch to a profile"),
    c("profiles save", (1, 1), &["yes"], "<name> [--yes]", "Make a profile from the mods that are on. --yes writes over the one with that name"),
    c("profiles rename", (2, 2), &[], "<profile> <new name>", "Give a profile another name"),
    c("profiles remove", (1, 1), &["yes"], "<profile> --yes", "Delete a profile. The mods stay"),
    c("problems", (0, 0), &[], "", "Broken mods, mods that clash, and keys that clash"),
    c("fix", (0, MANY), &["all", "untested", "i-trust-this-program"], "<mod>... | --all [--untested] [--i-trust-this-program]", "Fix broken mods, with a backup. --untested also makes the fixes nobody has checked"),
    c("import list", (0, 0), &[], "", "Other mod managers on this PC and what they have"),
    c("import bring", (0, 1), &["all", "yes", "download-missing", "launch-arguments"], "<manager> | --all [--yes] [--download-missing] [--launch-arguments]", "Bring their mods, presets and settings over"),
    c("play", (0, 1), &["without-mods"], "[game] [--without-mods]", "Start a game"),
    c("reload", (0, 0), &[], "", "Load your changes in the running game"),
    c("undo", (0, 0), &[], "", "Take back the last change"),
    c("redo", (0, 0), &[], "", "Make the change undo took back"),
    c("settings list", (0, MANY), &[], "[words]", "Settings you can change from here"),
    c("settings get", (1, 1), &[], "<setting>", "What a setting is on"),
    c("settings set", (2, 2), &["yes"], "<setting> <value> [--yes]", "Change a setting. Without --yes it says when that would delete something"),
    c("commands", (0, MANY), &[], "[words]", "Every command inside gachamod, for call"),
    c("call", (1, MANY), &["yes", "i-trust-this-program"], "<command> ['<json>' | name=value... | -]", "Run one of those. - reads the arguments from stdin"),
];

/// What a first word alone means ("mods" is "mods list"). The bool: words after it can go to that one ("toggles Ellen").
const ALONE: &[(&str, &str, bool)] = &[("games", "games list", false), ("mods", "mods list", true), ("downloads", "downloads list", false), ("updates", "updates list", false), ("toggles", "toggles list", true), ("profiles", "profiles list", false), ("import", "import list", false), ("settings", "settings list", true)];

/// Options every command takes.
const EVERYWHERE: &[&str] = &["game", "json", "no-start"];
/// Options with a word after them. The rest are there or not.
const WITH_VALUE: &[&str] = &["game", "character", "to", "sort", "page", "file", "pick"];

#[derive(Debug, Clone, PartialEq)]
pub enum Typed {
    /// "" or a command's first word.
    Help(String),
    Guide,
    Version,
    /// Put the program's folder on PATH, take it off, or say whether it's there.
    Path(Option<bool>),
    Ask { verb: &'static str, args: Vec<String>, opts: Map<String, Value>, json: bool, start: bool },
}

/// Read the words after the program's name. An error is what to tell the person.
pub fn read(typed: &[String]) -> Result<Typed, String> {
    let (mut words, mut opts): (Vec<String>, Vec<(String, Option<String>)>) = (Vec::new(), Vec::new());
    let mut rest = typed.iter();
    while let Some(w) = rest.next() {
        if w == "--" { words.extend(rest.by_ref().cloned()); break; }
        let Some(long) = w.strip_prefix("--") else {
            match w.as_str() {
                "-h" | "-?" | "/?" => opts.push(("help".into(), None)),
                "-V" => opts.push(("version".into(), None)),
                // "-" alone is stdin
                s if s.len() == 2 && s.starts_with('-') && s.as_bytes()[1].is_ascii_alphabetic() => return Err(format!("I don't know {s}. Options are written out, like --json")),
                _ => words.push(w.clone()),
            }
            continue;
        };
        let (name, mut value) = match long.split_once('=') { Some((n, v)) => (n.to_ascii_lowercase(), Some(v.to_string())), None => (long.to_ascii_lowercase(), None) };
        if WITH_VALUE.contains(&name.as_str()) {
            if value.is_none() { value = rest.next().cloned(); }
            if value.as_ref().is_none_or(|v| v.is_empty() || v.starts_with("--")) { return Err(format!("--{name} needs a word after it")); }
        } else if value.is_some() { return Err(format!("--{name} doesn't take a value")); }
        opts.push((name, value));
    }
    let given = |n: &str| opts.iter().any(|(o, _)| o == n);
    let first = words.first().map(|w| w.to_ascii_lowercase());
    if given("version") || first.as_deref() == Some("version") { return Ok(Typed::Version); }
    match first.as_deref() {
        None => return Ok(Typed::Help(String::new())),
        Some("help") => return Ok(Typed::Help(words.get(1).map(|w| w.to_ascii_lowercase()).unwrap_or_default())),
        Some(w) if given("help") => return Ok(Typed::Help(w.into())),
        Some("guide") => return Ok(Typed::Guide),
        Some("path") => return match words.get(1).map(String::as_str) {
            None => Ok(Typed::Path(None)), Some("on") => Ok(Typed::Path(Some(true))), Some("off") => Ok(Typed::Path(Some(false))),
            Some(_) => Err("path takes on or off".into()),
        },
        _ => {}
    }
    let (cmd, args) = find(&words)?;
    let mut out = Map::new();
    let (mut json, mut start) = (false, true);
    for (name, value) in opts {
        if !EVERYWHERE.contains(&name.as_str()) && !cmd.opts.contains(&name.as_str()) { return Err(format!("{} has no --{name}. {}", cmd.verb, usage(cmd))); }
        match name.as_str() { "json" => json = true, "no-start" => start = false, _ => { out.insert(name, value.map_or(Value::Bool(true), Value::String)); } }
    }
    if args.len() < cmd.words.0 || args.len() > cmd.words.1 { return Err(usage(cmd)); }
    if cmd.words == (0, MANY) || cmd.words == (0, 1) {
        // "updates get" and "fix" with nothing named could mean every mod: that has to be said
        if args.is_empty() && cmd.opts.contains(&"all") && !out.contains_key("all") { return Err(usage(cmd)); }
    }
    Ok(Typed::Ask { verb: cmd.verb, args, opts: out, json, start })
}

fn find(words: &[String]) -> Result<(&'static Command, Vec<String>), String> {
    let first = words[0].to_ascii_lowercase();
    let by = |v: &str| COMMANDS.iter().find(|c| c.verb == v);
    if let Some(cmd) = by(&first) { return Ok((cmd, words[1..].to_vec())); }
    let Some(alone) = ALONE.iter().find(|a| a.0 == first) else { return Err(format!("I don't know \"{}\". gachamod-cli help lists what there is", words[0])) };
    let Some(second) = words.get(1) else { return Ok((by(alone.1).expect("ALONE names a command"), Vec::new())) };
    if let Some(cmd) = by(&format!("{first} {}", second.to_ascii_lowercase())) { return Ok((cmd, words[2..].to_vec())); }
    if alone.2 { return Ok((by(alone.1).expect("ALONE names a command"), words[1..].to_vec())); }
    let subs: Vec<&str> = COMMANDS.iter().filter_map(|c| c.verb.strip_prefix(&format!("{first} "))).collect();
    Err(format!("{first} has no \"{second}\". There's {}", subs.join(", ")))
}

fn usage(c: &Command) -> String { format!("Write it like this: gachamod-cli {}{}{}", c.verb, if c.usage.is_empty() { "" } else { " " }, c.usage) }

/// "help mods": every command that starts with that word, with its options.
pub fn help_for(word: &str) -> Option<String> {
    let list: Vec<&Command> = COMMANDS.iter().filter(|c| c.verb == word || c.verb.split(' ').next() == Some(word)).collect();
    if list.is_empty() { return None; }
    Some(list.iter().map(|c| format!("gachamod-cli {} {}\n    {}", c.verb, c.usage, c.about).replace(" \n", "\n")).collect::<Vec<_>>().join("\n"))
}

/// The arguments of `call`, as one JSON object: JSON as it is, `name=value` pairs (a value that is JSON counts as that), or
/// "-" for JSON on stdin.
pub fn call_args(words: &[String], stdin: impl FnOnce() -> std::io::Result<String>) -> Result<Value, String> {
    let object = |text: &str| match serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}').trim()) {
        Ok(v @ Value::Object(_)) => Ok(v),
        Ok(_) => Err("The arguments have to be a JSON object, like {\"game\":\"zzz\"}".to_string()),
        Err(e) => Err(format!("Couldn't read the arguments as JSON ({e}). Windows PowerShell takes the quotes out of them. Write name=value instead (game=zzz on=true), or use - and send the JSON to stdin")),
    };
    match words {
        [] => Ok(Value::Object(Map::new())),
        [one] if one == "-" => object(&stdin().map_err(|e| format!("Couldn't read stdin: {e}"))?),
        [one] if one.trim_start().starts_with('{') => object(one),
        pairs => {
            let mut out = Map::new();
            for p in pairs {
                let (name, value) = p.split_once('=').filter(|(n, _)| !n.is_empty()).ok_or_else(|| format!("I can't read \"{p}\". Write name=value, like game=zzz"))?;
                out.insert(name.into(), serde_json::from_str(value).unwrap_or_else(|_| Value::String(value.into())));
            }
            Ok(Value::Object(out))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(s: &str) -> Vec<String> { s.split('|').filter(|w| !w.is_empty()).map(String::from).collect() }
    fn asked(s: &str) -> (&'static str, Vec<String>, Value) {
        match read(&words(s)) { Ok(Typed::Ask { verb, args, opts, .. }) => (verb, args, Value::Object(opts)), other => panic!("{s}: {other:?}") }
    }

    #[test]
    fn a_word_alone_lists() {
        for (typed, verb) in [("mods", "mods list"), ("profiles", "profiles list"), ("status", "status"), ("MODS|List", "mods list"), ("import", "import list")] { assert_eq!(asked(typed).0, verb); }
        assert_eq!(asked("toggles|Ellen Maid"), ("toggles list", words("Ellen Maid"), serde_json::json!({})));
        assert_eq!(asked("toggles|set|Ellen|hat|on"), ("toggles set", words("Ellen|hat|on"), serde_json::json!({})));
        assert_eq!(asked("mods|ellen|--on"), ("mods list", words("ellen"), serde_json::json!({ "on": true })));
    }

    #[test]
    fn options_go_anywhere() {
        let want = ("mods off", words("Ellen Maid|Jane"), serde_json::json!({ "game": "zzz" }));
        for typed in ["mods|off|Ellen Maid|Jane|--game|zzz", "--game=zzz|mods|off|Ellen Maid|Jane", "mods|--game|zzz|off|Ellen Maid|Jane"] { assert_eq!(asked(typed), want, "{typed}"); }
        assert!(matches!(read(&words("status|--json|--no-start")), Ok(Typed::Ask { json: true, start: false, .. })));
        // a mod whose name starts like an option
        assert_eq!(asked("mods|off|--|--weird").1, words("--weird"));
    }

    #[test]
    fn a_yes_is_only_there_when_it_was_typed() {
        assert_eq!(asked("mods|remove|Ellen").2, serde_json::json!({}));
        assert_eq!(asked("mods|remove|Ellen|--yes").2, serde_json::json!({ "yes": true }));
        assert_eq!(asked("settings|set|trash-days|0|--yes").2, serde_json::json!({ "yes": true }));
        assert_eq!(asked("settings|set|trash-days|7|--yes").2, serde_json::json!({ "yes": true }));
        // and only where it means something
        assert!(read(&words("mods|off|Ellen|--yes")).is_err());
        assert!(read(&words("mods|remove|Ellen|--yes=1")).is_err());
    }

    #[test]
    fn what_is_wrong_is_said() {
        for (typed, says) in [("frobnicate", "I don't know \"frobnicate\""), ("profiles|explode", "profiles has no \"explode\". There's list, show, switch"), ("mods|off", "Write it like this: gachamod-cli mods off <mod>..."),
            ("mods|list|--nope", "mods list has no --nope"), ("mods|move|a|--to", "--to needs a word after it"), ("mods|move|a|--to|--json", "--to needs a word after it"),
            ("fix", "Write it like this"), ("updates|get", "Write it like this"), ("mods|list|-x", "I don't know -x")] {
            let e = read(&words(typed)).unwrap_err();
            assert!(e.starts_with(says), "{typed}: {e}");
        }
        assert_eq!(asked("fix|--all").2, serde_json::json!({ "all": true }));
    }

    #[test]
    fn help_version_and_guide_need_no_gachamod() {
        assert_eq!(read(&[]), Ok(Typed::Help(String::new())));
        assert_eq!(read(&words("--help")), Ok(Typed::Help(String::new())));
        assert_eq!(read(&words("mods|off|--help")), Ok(Typed::Help("mods".into())));
        assert_eq!(read(&words("help|mods")), Ok(Typed::Help("mods".into())));
        assert_eq!(read(&words("--version")), Ok(Typed::Version));
        assert_eq!(read(&words("guide")), Ok(Typed::Guide));
        assert_eq!(read(&words("path|on")), Ok(Typed::Path(Some(true))));
        assert!(help_for("mods").unwrap().contains("gachamod-cli mods remove <mod>... --yes\n    Remove mods.") && help_for("nope").is_none());
    }

    #[test]
    fn every_command_is_found_by_its_own_name() {
        for c in COMMANDS {
            let (found, _) = find(&c.verb.split(' ').map(String::from).collect::<Vec<_>>()).unwrap();
            assert_eq!(found.verb, c.verb);
        }
        assert!(ALONE.iter().all(|a| COMMANDS.iter().any(|c| c.verb == a.1)));
    }

    #[test]
    fn calls_take_json_pairs_or_stdin() {
        let none = || -> std::io::Result<String> { panic!("stdin wasn't asked for") };
        let want = serde_json::json!({ "game": "zzz", "ids": ["a", "b"], "on": true, "name": "a=b" });
        assert_eq!(call_args(&[r#"{"game":"zzz","ids":["a","b"],"on":true,"name":"a=b"}"#.into()], none).unwrap(), want);
        assert_eq!(call_args(&words(r#"game=zzz|ids=["a","b"]|on=true|name=a=b"#), none).unwrap(), want);
        assert_eq!(call_args(&words("-"), || Ok("\u{feff}{\"game\":\"zzz\"}\r\n".into())).unwrap(), serde_json::json!({ "game": "zzz" }));
        assert_eq!(call_args(&[], none).unwrap(), serde_json::json!({}));
        // as Windows PowerShell hands it over
        assert!(call_args(&words("{game:zzz}"), none).unwrap_err().contains("PowerShell"));
        assert!(call_args(&words("[1]"), none).is_err() && call_args(&words("zzz"), none).is_err());
    }
}
