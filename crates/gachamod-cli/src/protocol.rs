//! What gachamod-cli and gachamod say to each other: one line of JSON from the command line (`Ask`), then lines back
//! (`Say`), the last of which is `Done` or `Failed`. They meet on a named pipe that belongs to one Windows user (a
//! socket in the user's own folder on Linux).
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::path::Path;

/// Goes up when an old gachamod-cli and a new gachamod (or the other way round) can't understand each other.
pub const VERSION: u32 = 1;
/// The longest line either side reads.
pub const LONGEST: usize = 8 * 1024 * 1024;

/// One thing to do: "mods off", its words, and its options by name ("game": "zzz", "yes": true).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ask {
    pub v: u32,
    pub verb: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub opts: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "say", rename_all = "camelCase")]
pub enum Say {
    /// How far it is. Any number of these.
    Note { text: String },
    Done { #[serde(default)] text: String, #[serde(default)] data: Value },
    /// `why`: "ask" when it needs a yes or a choice first, else what went wrong in a word.
    Failed { text: String, #[serde(default)] why: String, #[serde(default)] data: Value },
}

impl Say {
    pub fn failed(why: &str, text: impl Into<String>) -> Say { Say::Failed { text: text.into(), why: why.into(), data: Value::Null } }
    pub fn last(&self) -> bool { !matches!(self, Say::Note { .. }) }
    /// As the line that goes over the pipe.
    pub fn line(&self) -> String { format!("{}\n", serde_json::to_string(self).unwrap_or_default()) }
}

/// A line from the command line. An error says what gachamod answers instead.
pub fn read_ask(line: &str) -> Result<Ask, Say> {
    let ask: Ask = serde_json::from_str(line).map_err(|_| Say::failed("protocol", "gachamod couldn't read that. Is this gachamod-cli from the same version?"))?;
    if ask.v != VERSION { return Err(Say::failed("protocol", "This gachamod-cli is from another version than the gachamod that runs. Close gachamod, open it again, and use the gachamod-cli next to it")); }
    Ok(ask)
}

/// A sandbox copy (gacha-core sandbox.rs) has a line of its own, so nothing typed for it reaches the real one.
fn suffix(sandbox: Option<&Path>) -> String {
    let Some(p) = sandbox else { return String::new() };
    let text = p.components().collect::<std::path::PathBuf>().to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase();
    let hash = text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    format!("-{hash:016x}")
}

/// Where the two meet, for the user who runs this.
#[cfg(windows)]
pub fn address(sandbox: Option<&Path>) -> std::io::Result<String> {
    Ok(format!(r"\\.\pipe\gachamod-cli-{}{}", crate::connect::user()?, suffix(sandbox)))
}
#[cfg(not(windows))]
pub fn address(sandbox: Option<&Path>) -> std::io::Result<String> {
    let set = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(std::path::PathBuf::from);
    let dir = set("XDG_RUNTIME_DIR").or_else(|| set("HOME").map(|h| h.join(".cache")))
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "neither XDG_RUNTIME_DIR nor HOME is set"))?;
    std::fs::create_dir_all(&dir)?;
    Ok(dir.join(format!("gachamod-cli{}.sock", suffix(sandbox))).to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask() -> Ask {
        let opts = serde_json::json!({ "game": "zzz", "yes": true }).as_object().unwrap().clone();
        Ask { v: VERSION, verb: "mods off".into(), args: vec!["Ellen \"Maid\"\nOutfit".into()], opts }
    }

    #[test]
    fn an_ask_is_one_line_and_comes_back_the_same() {
        let line = serde_json::to_string(&ask()).unwrap();
        assert!(!line.contains('\n'));
        assert_eq!(read_ask(&line).unwrap(), ask());
    }

    #[test]
    fn another_version_or_something_else_is_told_so() {
        let other = serde_json::to_string(&Ask { v: VERSION + 1, ..ask() }).unwrap();
        for line in [other.as_str(), "GET / HTTP/1.1", "{}", ""] {
            assert!(matches!(read_ask(line), Err(Say::Failed { why, .. }) if why == "protocol"), "{line}");
        }
    }

    #[test]
    fn answers_say_when_they_are_the_last() {
        let done = Say::Done { text: "Turned off Ellen".into(), data: serde_json::json!({ "changed": 1 }) };
        assert!(done.last() && Say::failed("ask", "Add --yes").last() && !Say::Note { text: "40%".into() }.last());
        assert_eq!(serde_json::from_str::<Say>(done.line().trim()).unwrap(), done);
        // the window's page leaves out what it doesn't have
        assert_eq!(serde_json::from_str::<Say>(r#"{"say":"failed","text":"No"}"#).unwrap(), Say::failed("", "No"));
    }

    #[test]
    fn a_sandbox_has_its_own_address() {
        let real = address(None).unwrap();
        let a = address(Some(Path::new(r"C:\Temp\sb one"))).unwrap();
        assert!(a != real && a.starts_with(real.trim_end_matches(".sock")));
        #[cfg(windows)]
        assert_eq!(a, address(Some(Path::new(r"c:/temp/SB one\"))).unwrap());
        assert_ne!(a, address(Some(Path::new(r"C:\Temp\sb two"))).unwrap());
    }
}
