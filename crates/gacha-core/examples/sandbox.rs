//! Builds sandbox folders for scripts/sandbox.mjs (gacha_core::sandbox), printing what it made as one JSON line.
//! Owner: SYSTEM area (testing).
//!
//! `cargo run -q -p gacha-core --example sandbox -- managers`
//! `... -- fresh <base> [game,game]`, `... -- from <base> <manager> [game]`, `... -- copy <base> <game> <folder>`

use gacha_core::sandbox::{self, Made};
use gacha_core::{fixtures, Error, Result};
use std::path::{Path, PathBuf};

/// A new sandbox folder under `base`, filled by `fill`; removed again when filling fails.
fn within(base: &Path, tag: &str, fill: impl FnOnce(&PathBuf) -> Result<Made>) -> Result<Made> {
    let root = sandbox::new_root(base, tag)?;
    fill(&root).inspect_err(|_| { let _ = std::fs::remove_dir_all(&root); })
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map(String::as_str);
    let made = match (arg(0), arg(1).map(Path::new)) {
        (Some("managers"), _) => {
            println!("{}", serde_json::to_string(&fixtures::managers()).unwrap_or_default());
            return;
        }
        (Some("fresh"), Some(base)) => {
            let games: Vec<String> = arg(2).map(|g| g.split(',').filter(|s| !s.is_empty()).map(String::from).collect()).unwrap_or_default();
            let tag = format!("fresh-{}", if games.len() == 1 { games[0].as_str() } else { "all" });
            within(base, &tag, |r| sandbox::make_fresh(r, &games))
        }
        (Some("from"), Some(base)) => match arg(2) {
            Some(m) => within(base, &format!("{m}-{}", arg(3).unwrap_or("")), |r| sandbox::make_from(r, m, arg(3))),
            None => Err(Error::Invalid("from needs a manager".into())),
        },
        (Some("copy"), Some(base)) => match (arg(2), arg(3)) {
            (Some(g), Some(f)) => within(base, &format!("copy-{g}"), |r| sandbox::make_copy(r, g, Path::new(f))),
            _ => Err(Error::Invalid("copy needs a game and a folder".into())),
        },
        _ => Err(Error::Invalid("usage: managers | fresh <base> [games] | from <base> <manager> [game] | copy <base> <game> <folder>".into())),
    };
    match made {
        Ok(m) => println!("{}", serde_json::to_string(&m).unwrap_or_default()),
        Err(e) => { eprintln!("{e}"); std::process::exit(1); }
    }
}
