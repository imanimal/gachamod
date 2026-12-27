//! What gachamod reads of Windows' registry to find games, launchers and apps. A sandbox copy (sandbox.rs) never sees the
//! real one: it reads the made-up one fixtures.rs keeps in `<sandbox>/registry.json`, or nothing. Owner: SYSTEM area.
//!
//! The file: `{ "HKCU\\Software\\Valve\\Steam": { "SteamPath": "C:/Steam" } }`, a key's default value under "".

use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hive { User, Machine, Classes }

impl Hive {
    fn name(self) -> &'static str { match self { Hive::User => "HKCU", Hive::Machine => "HKLM", Hive::Classes => "HKCR" } }
}

/// An open key: a real one, or one of a sandbox's.
pub enum Key {
    #[cfg(windows)]
    Real(winreg::RegKey),
    Made { all: Map<String, Value>, at: String },
}

pub fn file(sandbox: &Path) -> PathBuf { sandbox.join("registry.json") }

fn read(sandbox: &Path) -> Map<String, Value> { std::fs::read(file(sandbox)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }

/// `name` is `under`, or a key in it: the part of it after `under`.
fn below<'a>(name: &'a str, under: &str) -> Option<&'a str> {
    let (head, rest) = (name.get(..under.len())?, name.get(under.len()..)?);
    head.eq_ignore_ascii_case(under).then_some(rest).filter(|r| r.is_empty() || r.starts_with('\\'))
}

pub fn open(hive: Hive, path: &str) -> Option<Key> {
    if let Some(sandbox) = crate::sandbox::root() { return Key::Made { all: read(&sandbox), at: hive.name().into() }.sub(path); }
    #[cfg(windows)]
    {
        use winreg::enums::{HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
        let root = match hive { Hive::User => HKEY_CURRENT_USER, Hive::Machine => HKEY_LOCAL_MACHINE, Hive::Classes => HKEY_CLASSES_ROOT };
        winreg::RegKey::predef(root).open_subkey(path).ok().map(Key::Real)
    }
    #[cfg(not(windows))]
    { let _ = path; None }
}

impl Key {
    pub fn sub(&self, name: &str) -> Option<Key> {
        match self {
            #[cfg(windows)]
            Key::Real(k) => k.open_subkey(name).ok().map(Key::Real),
            Key::Made { all, at } => {
                let at = format!("{at}\\{name}");
                all.keys().any(|k| below(k, &at).is_some()).then(|| Key::Made { all: all.clone(), at })
            }
        }
    }
    /// The names of the keys in it.
    pub fn subs(&self) -> Vec<String> {
        match self {
            #[cfg(windows)]
            Key::Real(k) => k.enum_keys().flatten().collect(),
            Key::Made { all, at } => {
                let mut out: Vec<String> = all.keys().filter_map(|k| below(k, at)?.split('\\').nth(1).map(String::from)).collect();
                out.dedup();
                out
            }
        }
    }
    /// A text value; the default one is "".
    pub fn text(&self, name: &str) -> Option<String> {
        match self {
            #[cfg(windows)]
            Key::Real(k) => k.get_value(name).ok(),
            Key::Made { .. } => self.values()?.get(name)?.as_str().map(String::from),
        }
    }
    /// The names of its values.
    pub fn names(&self) -> Vec<String> {
        match self {
            #[cfg(windows)]
            Key::Real(k) => k.enum_values().flatten().map(|(n, _)| n).collect(),
            Key::Made { .. } => self.values().into_iter().flatten().map(|(n, _)| n.clone()).collect(),
        }
    }
    fn values(&self) -> Option<&Map<String, Value>> {
        match self {
            #[cfg(windows)]
            Key::Real(_) => None,
            Key::Made { all, at } => all.iter().find(|(k, _)| k.eq_ignore_ascii_case(at)).and_then(|(_, v)| v.as_object()),
        }
    }
}

/// Add a key's text values to a sandbox's made-up registry.
pub(crate) fn make(sandbox: &Path, hive: Hive, path: &str, values: &[(&str, &str)]) -> crate::error::Result<()> {
    let mut all = read(sandbox);
    let key = all.entry(format!("{}\\{path}", hive.name())).or_insert_with(|| Value::Object(Map::new()));
    if let Some(k) = key.as_object_mut() { k.extend(values.iter().map(|(n, v)| (n.to_string(), Value::from(*v)))); }
    std::fs::write(file(sandbox), serde_json::to_string_pretty(&all)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sandbox_reads_only_its_made_up_registry() {
        let d = tempfile::tempdir().unwrap();
        crate::sandbox::with_root(d.path(), || {
            // these are on every Windows PC
            assert!(open(Hive::Machine, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall").is_none());
            assert!(open(Hive::Classes, "http").is_none());
            let uninstall = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
            make(d.path(), Hive::User, &format!("{uninstall}\\A"), &[("DisplayName", "App A"), ("InstallLocation", r"C:\A")]).unwrap();
            make(d.path(), Hive::User, &format!("{uninstall}\\B"), &[("DisplayName", "App B")]).unwrap();
            make(d.path(), Hive::User, &format!("{uninstall}s"), &[("not", "it")]).unwrap();
            let k = open(Hive::User, &uninstall.to_lowercase()).unwrap();
            assert_eq!(k.subs(), ["A", "B"]);
            assert_eq!(k.sub("a").unwrap().text("InstallLocation").as_deref(), Some(r"C:\A"));
            assert_eq!(k.sub("B").unwrap().names(), ["DisplayName"]);
            assert!(k.sub("C").is_none() && k.names().is_empty() && open(Hive::Machine, uninstall).is_none());
        });
        #[cfg(windows)]
        assert!(open(Hive::Machine, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall").is_some_and(|k| !k.subs().is_empty()), "outside a sandbox it is the real one");
    }
}
