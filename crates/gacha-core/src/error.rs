use serde::Serialize;
use std::path::{Path, PathBuf};

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Errors the UI shows in plain language. `kind` lets the UI pick a tone or offer a fix.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Cancelled")]
    Cancelled,
    /// The game is running and the change would be lost or blocked (d3dx_user.ini is rewritten by 3DMigoto on exit).
    #[error("{0} is running. Close it, then try again")]
    GameRunning(String),
    /// Nothing is set up for this game yet (no Mods folder found).
    #[error("{0}")]
    NotSetUp(String),
    /// GameBanana answered with an error.
    #[error("GameBanana answered {status}: {message}")]
    Http { status: u16, message: String },
    /// Another site (GitHub, Enka.Network, an extension list) answered with an error. `message` says what didn't come.
    #[error("{site} answered {status}. {message}")]
    Site { site: String, status: u16, message: String },
    /// A site didn't answer at all. Made by `Error::unreachable`, which logs `detail` (the raw text).
    #[error("gachamod couldn't reach {site}. Check your connection, then try again")]
    Unreachable { site: String, detail: String },
    /// A site is turning this PC away for now. `wait` is how long, like "an hour".
    #[error("{site} is limiting requests from this PC for a while. Try again in {wait}")]
    RateLimited { site: String, wait: &'static str },
    /// A whole sentence about a connection that failed or dropped ("The connection to GameBanana dropped. Retry to
    /// resume"). A bare `?` on a reqwest error makes "Could not reach the server: <its text>".
    #[error("{0}")]
    Network(String),
    #[error("Unexpected answer from the server: {0}")]
    Decode(String),
    #[error("{}", io_text(.0))]
    Io(#[from] std::io::Error),
    /// A file error with the file or folder it happened on. Made with `.at(path)`.
    #[error("{}", io_text_at(.path, .source))]
    IoAt { path: PathBuf, source: std::io::Error },
    #[error("{}", db_text(.0))]
    Db(String),
    #[error("{0}")]
    Archive(String),
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    Conflict(String),
    /// What an Undo or a Redo would put back is gone for good, so trying again can't work.
    #[error("{0}")]
    Gone(String),
    /// A downloaded fixer the player hasn't said yes to as it is now (fixers/consent.rs). The window asks, then tries
    /// again.
    #[error("gachamod hasn't asked you about this fixer yet, so it didn't run. Try again")]
    AskFirst,
    /// A plain sentence with the raw text behind it (an OS error, a path, an exit code). The full text goes to the log;
    /// a toast shows `message` and keeps `detail` behind its expand. Made with `Error::detailed`.
    #[error("{message} ({detail})")]
    Detailed { kind: &'static str, message: String, detail: String },
    /// A stub the skeleton left for an area that is not built yet.
    #[error("Not built yet: {0}")]
    Todo(&'static str),
}

impl Error {
    pub fn kind(&self) -> &'static str {
        match self {
            Error::Cancelled => "cancelled",
            Error::GameRunning(_) => "game_running",
            Error::NotSetUp(_) => "not_set_up",
            Error::Http { .. } | Error::Site { .. } => "http",
            Error::Unreachable { .. } | Error::Network(_) => "network",
            Error::RateLimited { .. } => "rate_limited",
            Error::Decode(_) => "decode",
            Error::Io(_) | Error::IoAt { .. } => "io",
            Error::Db(_) => "db",
            Error::Archive(_) => "archive",
            Error::Invalid(_) => "invalid",
            Error::Conflict(_) => "conflict",
            Error::Gone(_) => "gone",
            Error::AskFirst => "ask_first",
            Error::Detailed { kind, .. } => kind,
            Error::Todo(_) => "todo",
        }
    }

    /// `base`'s sentence and kind, with `detail` (the raw text) kept apart from it.
    pub fn detailed(base: Error, detail: impl std::fmt::Display) -> Error {
        Error::Detailed { kind: base.kind(), message: base.to_string(), detail: detail.to_string() }
    }

    /// The sentence a toast shows and the raw text it keeps behind its expand, when the full message has a raw part.
    pub fn parts(&self) -> Option<(String, String)> {
        match self {
            Error::Detailed { message, detail, .. } => Some((message.clone(), detail.clone())),
            Error::Unreachable { detail, .. } => Some((self.to_string(), detail.clone())),
            Error::Decode(raw) => Some(("Unexpected answer from the server".into(), raw.clone())),
            Error::Io(e) => Some(io_parts(e)),
            Error::IoAt { path, source } => {
                if source.kind() == std::io::ErrorKind::NotFound || matches!(source.raw_os_error(), Some(2 | 3)) {
                    let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
                    return Some((format!("{name} isn't there anymore. It may have been moved or deleted"), path.display().to_string()));
                }
                Some((io_parts(source).0, format!("{}\n{source}", path.display())))
            }
            _ => None,
        }
    }

    /// `site` didn't answer. The player sees one plain sentence; the raw text goes to gachamod.log.
    pub fn unreachable(site: impl Into<String>, detail: impl std::fmt::Display) -> Error {
        let (site, detail) = (site.into(), detail.to_string());
        crate::logs::warn(format!("couldn't reach {site}: {detail}"));
        Error::Unreachable { site, detail }
    }
}

/// `.at(path)` on a file call names the file or folder in the error, so a missing one is named.
pub trait IoAt<T> {
    fn at(self, path: impl AsRef<Path>) -> Result<T>;
}

impl<T> IoAt<T> for std::result::Result<T, std::io::Error> {
    fn at(self, path: impl AsRef<Path>) -> Result<T> {
        self.map_err(|source| Error::IoAt { path: path.as_ref().to_path_buf(), source })
    }
}

/// ERROR_VIRUS_INFECTED: Windows' code for a file an antivirus stopped.
pub(crate) const VIRUS: i32 = 225;
/// ERROR_VIRUS_DELETED: and one it took away.
pub(crate) const VIRUS_DELETED: i32 = 226;

/// A file error in words a player can act on. Windows' own text is kept where it already says what happened.
pub(crate) fn io_text(e: &std::io::Error) -> String {
    use std::io::ErrorKind as K;
    match (e.raw_os_error(), e.kind()) {
        // ERROR_SHARING_VIOLATION, ERROR_LOCK_VIOLATION
        (Some(32 | 33), _) => "A file is in use by another program. Close the game or the tool using it, then try again".into(),
        (Some(VIRUS | VIRUS_DELETED), _) => "An antivirus blocked a file. Allow it there (Windows Security lists it under Protection history), then try again".into(),
        // ERROR_CLOUD_FILE_: the provider isn't running, no sign-in, no resources, no network, unsuccessful, cancelled, ended, too slow
        (Some(362 | 386..=389 | 398 | 404 | 426), _) if cfg!(windows) => "A file is only online (in OneDrive) and didn't download. Start OneDrive and check your connection, then try again".into(),
        (_, K::StorageFull | K::QuotaExceeded) => "The drive is full. Free some space, then try again".into(),
        // sharing violations are above: what's left is mostly a read-only file or a protected folder
        (_, K::PermissionDenied) if !cfg!(windows) => "The system didn't let gachamod change a file. Check the folder's permissions, then try again".into(),
        // a restart as administrator changes nothing for a gachamod that is one
        (_, K::PermissionDenied) if crate::devtools::self_elevated() => "Windows didn't let gachamod change a file. Close any program using it and try again".into(),
        (_, K::PermissionDenied) => "Windows didn't let gachamod change a file. If it's in a protected folder like Program Files, restart gachamod as administrator. Otherwise close any program using it and try again".into(),
        (_, K::InvalidFilename) => format!("A file name isn't allowed on Windows ({e})"),
        // ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND: Windows' text doesn't say which one
        (Some(2 | 3), _) | (_, K::NotFound) => "A file or folder went missing while gachamod used it. An antivirus or another program may have moved it. Try again".into(),
        _ => format!("{UNKNOWN} ({e}). Try again"),
    }
}

/// How a file error starts that gachamod has no words of its own for.
const UNKNOWN: &str = "Windows couldn't read or write a file";

/// A file error as a sentence without Windows' own words, and those words, which only show behind a toast's expand.
fn io_parts(e: &std::io::Error) -> (String, String) {
    let raw = e.to_string();
    let text = io_text(e);
    let brief = if e.kind() == std::io::ErrorKind::InvalidFilename { "A file name isn't allowed on Windows".into() }
        else if text.starts_with(UNKNOWN) { format!("{UNKNOWN}. Try again") }
        else { text };
    (brief, raw)
}

/// A database error in words a player can act on. gachamod's own sentences ("The local database is stuck...") show
/// as they are; SQLite's text keeps a prefix that says where it came from.
fn db_text(raw: &str) -> String {
    let low = raw.to_ascii_lowercase();
    if low.contains("database is locked") || low.contains("database table is locked") || low.contains("database is busy") {
        "gachamod's data is busy. Close any other copy of gachamod, then try again".into()
    } else if low.contains("database or disk is full") {
        "The drive is full. Free some space, then try again".into()
    } else if raw.starts_with("The local database") {
        raw.into()
    } else {
        format!("Local database: {raw}")
    }
}

/// `io_text` with the file or folder named.
fn io_text_at(path: &Path, e: &std::io::Error) -> String {
    use std::io::ErrorKind as K;
    if e.kind() == K::NotFound || matches!(e.raw_os_error(), Some(2 | 3)) {
        return format!("{} isn't there anymore. It may have been moved or deleted", path.display());
    }
    format!("{} ({})", io_text(e), path.display())
}

impl From<reqwest::Error> for Error {
    fn from(e: reqwest::Error) -> Self {
        if e.is_decode() { Error::Decode(e.to_string()) } else { Error::Network(format!("Could not reach the server: {}", e.without_url())) }
    }
}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self { Error::Decode(e.to_string()) }
}

/// Sent to the UI as `{ kind, message }`, plus `brief` and `detail` when the message has a raw part (`parts`): the
/// toast shows `brief` and keeps `detail` behind its expand, while `message` stays whole for the log.
impl Serialize for Error {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let parts = self.parts();
        let mut st = s.serialize_struct("Error", if parts.is_some() { 4 } else { 2 })?;
        st.serialize_field("kind", self.kind())?;
        st.serialize_field("message", &self.to_string())?;
        if let Some((brief, detail)) = parts {
            st.serialize_field("brief", &brief)?;
            st.serialize_field("detail", &detail)?;
        }
        st.end()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_is_named() {
        let e = std::fs::read("no-such-folder/none.txt").at("no-such-folder/none.txt").unwrap_err();
        assert_eq!(e.kind(), "io");
        assert!(e.to_string().starts_with("no-such-folder/none.txt isn't there"), "{e}");
    }

    #[test]
    fn raw_text_stays_out_of_the_brief() {
        let e = std::fs::read("no-such-folder/none.txt").at("no-such-folder/none.txt").unwrap_err();
        let (brief, detail) = e.parts().unwrap();
        assert_eq!(brief, "none.txt isn't there anymore. It may have been moved or deleted");
        assert_eq!(detail, "no-such-folder/none.txt");

        let e = Error::detailed(Error::NotSetUp("Windows couldn't find Wuthering Waves.exe".into()), r"D:\Games\Wuthering Waves.exe");
        assert_eq!(e.kind(), "not_set_up");
        assert_eq!(e.to_string(), r"Windows couldn't find Wuthering Waves.exe (D:\Games\Wuthering Waves.exe)");
        let json = serde_json::to_value(&e).unwrap();
        assert_eq!(json["brief"], "Windows couldn't find Wuthering Waves.exe");
        assert_eq!(json["detail"], r"D:\Games\Wuthering Waves.exe");

        // Windows' own words that io_text keeps whole get a plain sentence
        let e = Error::Io(std::io::Error::other("The directory is not empty. (os error 145)"));
        assert_eq!(e.parts().unwrap().0, "Windows couldn't read or write a file. Try again");
        assert_eq!(e.to_string(), "Windows couldn't read or write a file (The directory is not empty. (os error 145)). Try again");
        assert!(serde_json::to_value(Error::Invalid("x".into())).unwrap().get("detail").is_none());
    }

    #[test]
    fn site_errors_read_plainly() {
        let e = Error::Unreachable { site: "GitHub".into(), detail: "error sending request".into() };
        assert_eq!(e.to_string(), "gachamod couldn't reach GitHub. Check your connection, then try again");
        let e = Error::RateLimited { site: "GitHub".into(), wait: "an hour" };
        assert_eq!(e.kind(), "rate_limited");
    }

    #[test]
    fn database_errors_read_plainly() {
        assert_eq!(Error::Db("database is locked".into()).to_string(), "gachamod's data is busy. Close any other copy of gachamod, then try again");
        assert_eq!(Error::Db("database or disk is full".into()).to_string(), "The drive is full. Free some space, then try again");
        let stuck = "The local database is stuck after an earlier error. Restart gachamod";
        assert_eq!(Error::Db(stuck.into()).to_string(), stuck);
        assert_eq!(Error::Db("no such table: x".into()).to_string(), "Local database: no such table: x");
    }
}
