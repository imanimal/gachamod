//! gachamod's command line. The program is small and does nothing to mods by itself: it reads what was typed (args.rs),
//! hands it to the gachamod that runs (connect.rs, starting it in the background when none does) and prints the answer
//! (run.rs). gachamod's side is src-tauri/src/cli.rs, and what each word does is in src/cli/ of its window's page.
//!
//! The app and setup use this crate too: `protocol` and `rights` for the other end of the line, `path` for the switch that puts the
//! program's folder on PATH, `texts` for the instructions people give a chatbot. Owner: SYSTEM area (docs/cli.md).

pub mod args;
mod connect;
pub mod path;
pub mod protocol;
#[cfg(windows)]
pub mod rights;
mod run;
pub mod texts;

pub use run::{main, main_with};
