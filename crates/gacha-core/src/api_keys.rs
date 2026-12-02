//! The API keys the user pasted for the AI helper (Gemini, Claude, OpenAI). Each is kept in its own file in the AI
//! folder, sealed with Windows' data protection so only this Windows user can read it back, and out of settings
//! exports. The key never goes back to the window. Owner: SETTINGS/AI area.

use crate::{dpapi, Result};
use std::path::{Path, PathBuf};

/// The providers a key can be saved for, by the name its file takes.
pub const PROVIDERS: [&str; 3] = ["gemini", "claude", "openai"];

fn file(dir: &Path, provider: &str) -> PathBuf {
    dir.join(format!("{provider}.key"))
}

pub fn has(dir: &Path, provider: &str) -> bool {
    file(dir, provider).is_file()
}

/// The providers with a saved key.
pub fn saved(dir: &Path) -> Vec<&'static str> {
    PROVIDERS.into_iter().filter(|p| has(dir, p)).collect()
}

pub fn load(dir: &Path, provider: &str) -> Option<String> {
    let sealed = std::fs::read(file(dir, provider)).ok()?;
    String::from_utf8(dpapi::unprotect(&sealed).ok()?).ok().filter(|k| !k.is_empty())
}

pub fn save(dir: &Path, provider: &str, key: &str) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    crate::xxmi::write_atomic(&file(dir, provider), &dpapi::protect(key.as_bytes())?)
}

pub fn remove(dir: &Path, provider: &str) -> Result<()> {
    match std::fs::remove_file(file(dir, provider)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

/// A pasted key, trimmed, when it looks like one: 20 to 300 letters, digits, dashes and underscores. Checked before
/// it's sent anywhere.
pub fn shaped(key: &str) -> Option<&str> {
    let k = key.trim();
    (k.len() >= 20 && k.len() <= 300 && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')).then_some(k)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_a_pasted_keys_shape() {
        assert_eq!(shaped("  AIzaSyA-abcdefghijklmnopqrstuvwxyz_0123  "), Some("AIzaSyA-abcdefghijklmnopqrstuvwxyz_0123"));
        assert!(shaped("sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123456789").is_some());
        assert!(shaped("sk-proj-abcdefghijklmnopqrstuvwxyz_0123456789").is_some());
        assert!(shaped("a key with spaces in it 1234567").is_none());
        assert!(shaped("short").is_none());
    }
}
