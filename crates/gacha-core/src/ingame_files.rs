//! Program files gachamod puts into a game's own folder when the player turns something on that needs one there (ReShade, OptiScaler, a mod
//! loader). One list of them (`in-game-files.json` in gachamod's data folder), so nothing is forgotten: a file is known by its content, one
//! from anybody else is never overwritten or taken out, and the uninstaller clears them (src-setup jobs.rs). Owner: LIBRARY area.
use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const LIST: &str = "in-game-files.json";
static ONE: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
struct Item {
    owner: String, path: PathBuf, size: u64, sha256: String,
    /// The program in the game writes into it, so its content says nothing about whose it is.
    #[serde(default)] settings: bool,
    /// gachamod made the folder it lies in.
    #[serde(default)] folder: bool,
}
fn read(data: &Path) -> Vec<Item> {
    let all: Vec<Item> = std::fs::read(data.join(LIST)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    all.into_iter().filter(|i| may_be(&i.path)).collect()
}
/// The same before it is written again: an error when it can't be read now, so nobody writes over what is in it.
fn read_now(data: &Path) -> Result<Vec<Item>> {
    let all: Vec<Item> = crate::xxmi::read_own(&data.join(LIST))?;
    Ok(all.into_iter().filter(|i| may_be(&i.path)).collect())
}
/// Any program can write into gachamod's data folder, and gachamod may run as administrator: whatever the list says, only files with
/// these names beside an Unreal game's exe are ever touched (the same in src-setup jobs.rs).
fn may_be(path: &Path) -> bool {
    const NAMES: [&str; 11] = ["dxgi.dll", "ReShade64.dll", "ReShade.ini", "OptiScaler.ini", "amd_fidelityfx_dx12.dll", "amd_fidelityfx_upscaler_dx12.dll",
        "amd_fidelityfx_framegeneration_dx12.dll", "libxess.dll", "libxell.dll", "libxess_fg.dll", "D3D12Core.dll"];
    let parts: Vec<String> = path.components().rev().take(4).map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    let is = |i: usize, n: &str| parts.get(i).is_some_and(|p| p.eq_ignore_ascii_case(n));
    let own_folder = is(0, "D3D12Core.dll");
    let win = if own_folder { if !is(1, "D3D12_Optiscaler") { return false; } 2 } else { 1 };
    path.is_absolute() && !path.components().any(|c| matches!(c, std::path::Component::ParentDir)) && is(win, "Win64") && is(win + 1, "Binaries") && NAMES.iter().any(|n| is(0, n))
}
fn write(data: &Path, items: &[Item]) -> Result<()> { crate::xxmi::write_atomic(&data.join(LIST), &serde_json::to_vec_pretty(items)?) }

pub fn sha(path: &Path) -> Option<String> { std::fs::read(path).ok().map(|b| hex::encode(Sha256::digest(b))) }
fn unchanged(i: &Item) -> bool { std::fs::metadata(&i.path).is_ok_and(|m| m.len() == i.size) && sha(&i.path).as_deref() == Some(&i.sha256) }
/// Still gachamod's. A settings file is, unless somebody else's program took the place of the one it belongs to.
fn own(list: &[Item], i: &Item) -> bool {
    if !i.settings { return unchanged(i); }
    i.path.is_file() && !list.iter().any(|p| p.owner == i.owner && !p.settings && p.path.parent() == i.path.parent() && p.path.exists() && !unchanged(p))
}
/// The file there is one gachamod put there.
pub fn ours(data: &Path, path: &Path) -> bool { let list = read(data); list.iter().any(|i| i.path == path && own(&list, i)) }

/// One file: where it goes and where gachamod keeps its copy. `settings`: the program in the game writes into it. `sha`: what a program
/// file has to be, so one that somebody changed in gachamod's folder never gets into a game.
#[derive(Debug, Clone, PartialEq)]
pub struct File { pub to: PathBuf, pub from: PathBuf, pub settings: bool, pub sha: Option<&'static str> }

/// A file at one of these places that isn't gachamod's, by name.
pub fn other(data: &Path, files: &[File]) -> Option<String> {
    let list = read(data);
    files.iter().find(|f| f.to.exists() && !list.iter().any(|i| i.path == f.to && own(&list, i)) && sha(&f.to) != sha(&f.from))
        .map(|f| f.to.file_name().unwrap_or_default().to_string_lossy().into_owned())
}

/// Make `owner`'s files in games exactly these. Refuses when another program's file is in the way.
pub fn put(data: &Path, owner: &str, files: &[File]) -> Result<()> {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut list = read_now(data)?;
    if let Some(name) = other(data, files) {
        return Err(Error::Invalid(format!("{name} in the game's folder is from another app. Take it out with that app, then try again")));
    }
    drop_files(&mut list, |i| i.owner == owner && !files.iter().any(|f| f.to == i.path));
    for f in files {
        let gone = || Error::NotSetUp("A file it needs isn't here anymore. Turn it off and on again".into());
        let bytes = std::fs::read(&f.from).map_err(|_| gone())?;
        let sha256 = hex::encode(Sha256::digest(&bytes));
        if f.sha.is_some_and(|s| s != sha256) { return Err(gone()); }
        let folder = list.iter().any(|i| i.folder && i.path.parent() == f.to.parent()) || f.to.parent().is_some_and(|d| !d.exists());
        let item = Item { owner: owner.into(), path: f.to.clone(), size: bytes.len() as u64, sha256, settings: f.settings, folder };
        if list.contains(&item) && unchanged(&item) { continue; }
        // on the list first: if gachamod is closed in between, it still knows the file is its own
        list.retain(|i| i.path != f.to);
        list.push(item);
        write(data, &list)?;
        if let Some(d) = f.to.parent() { std::fs::create_dir_all(d)?; }
        // a copy, never a link: a link would have the rights of gachamod's folder, where any program can change it
        crate::xxmi::write_atomic(&f.to, &bytes)?;
    }
    write(data, &list)
}

/// Take everything on the list out, whoever's it is (before a reset forgets the list). How many a running game still holds.
pub fn take_all(data: &Path) -> u32 {
    let owners: std::collections::BTreeSet<String> = read(data).into_iter().map(|i| i.owner).collect();
    owners.iter().map(|o| take(data, o)).sum()
}

/// Take `owner`'s files out again. How many the running game still holds; those go the next time. With a list that can't be
/// read now, all of it waits for the next time.
pub fn take(data: &Path, owner: &str) -> u32 {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Ok(mut list) = read_now(data) else { return 1 };
    if !list.iter().any(|i| i.owner == owner) { return 0; }
    drop_files(&mut list, |i| i.owner == owner);
    let left = list.iter().filter(|i| i.owner == owner).count() as u32;
    let _ = write(data, &list);
    left
}
fn drop_files(list: &mut Vec<Item>, which: impl Fn(&Item) -> bool) {
    // whose they are is settled before the first one goes; one that changed since is another program's now
    let mine: Vec<bool> = list.iter().map(|i| own(list, i)).collect();
    let mut mine = mine.into_iter();
    list.retain(|i| {
        let mine = mine.next().unwrap_or(false);
        if !which(i) { return true; }
        let stays = mine && std::fs::remove_file(&i.path).is_err();
        // a folder made for it goes too when nothing is left in it
        if !stays && i.folder { if let Some(d) = i.path.parent() { let _ = std::fs::remove_dir(d); } }
        stays
    });
}

/// Puts files back while a launcher gets the game going: some clear out what they don't know before the start.
pub struct Keeper { pub data: PathBuf, pub owner: String, pub files: Vec<File> }
impl Keeper {
    pub fn look(&self) {
        if self.files.iter().all(|f| f.to.exists()) { return; }
        let back = put(&self.data, &self.owner, &self.files);
        crate::logs::info(format!("{}: files were gone from the game's folder before it started. Put back: {}", self.owner, back.is_ok()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn a_list_that_cant_be_read_forgets_no_file() {
        let d = tempfile::tempdir().unwrap();
        let (data, game) = (d.path().join("data"), d.path().join("game").join("Binaries").join("Win64"));
        std::fs::create_dir_all(&data).unwrap();
        let f = |n: &str| { std::fs::write(data.join(n), n).unwrap(); File { to: game.join(n), from: data.join(n), settings: false, sha: None } };
        put(&data, "reshade", &[f("dxgi.dll")]).unwrap();
        let held = crate::xxmi::hold(&data.join(LIST));
        let r = (put(&data, "loader", &[f("libxess.dll")]).is_err(), take(&data, "reshade"));
        drop(held);
        assert_eq!(r, (true, 1));
        assert_eq!((take(&data, "reshade"), game.join("dxgi.dll").exists()), (0, false));
    }

    #[test]
    fn only_our_own_files_come_and_go() {
        let d = tempfile::tempdir().unwrap();
        let (data, game) = (d.path().join("data"), d.path().join("game").join("Binaries").join("Win64"));
        for p in [&data, &game] { std::fs::create_dir_all(p).unwrap(); }
        let kept = |n: &str, b: &str| { let p = data.join(n); std::fs::write(&p, b).unwrap(); p };
        let f = |to: &str, from: &Path| File { to: game.join(to), from: from.into(), settings: to.ends_with(".ini"), sha: None };
        let (a, b) = (kept("a", "reshade"), kept("b", "opti"));

        put(&data, "sp.graphics", &[f("dxgi.dll", &a), f("D3D12_Optiscaler/D3D12Core.dll", &b)]).unwrap();
        put(&data, "sp.graphics", &[f("dxgi.dll", &a), f("D3D12_Optiscaler/D3D12Core.dll", &b)]).unwrap();
        assert!(game.join("dxgi.dll").is_file() && other(&data, &[f("dxgi.dll", &b)]).is_none(), "its own file may change");
        // another set: what isn't in it goes, and the folder made for it
        put(&data, "sp.graphics", &[f("dxgi.dll", &b)]).unwrap();
        assert_eq!(std::fs::read(game.join("dxgi.dll")).unwrap(), b"opti");
        assert!(!game.join("D3D12_Optiscaler").exists());
        // a launcher cleaned up
        std::fs::remove_file(game.join("dxgi.dll")).unwrap();
        Keeper { data: data.clone(), owner: "sp.graphics".into(), files: vec![f("dxgi.dll", &b)] }.look();
        assert!(game.join("dxgi.dll").is_file());
        assert_eq!(take(&data, "sp.graphics"), 0);
        assert_eq!(std::fs::read_dir(&game).unwrap().count(), 0);
        // somebody else's is never touched, also when it took the place of ours
        std::fs::write(game.join("dxgi.dll"), "theirs").unwrap();
        assert_eq!(other(&data, &[f("dxgi.dll", &a)]).as_deref(), Some("dxgi.dll"));
        assert!(put(&data, "sp.graphics", &[f("dxgi.dll", &a)]).is_err());
        std::fs::remove_file(game.join("dxgi.dll")).unwrap();
        put(&data, "sp.graphics", &[f("dxgi.dll", &a)]).unwrap();
        std::fs::remove_file(game.join("dxgi.dll")).unwrap();
        std::fs::write(game.join("dxgi.dll"), "theirs").unwrap();
        take(&data, "sp.graphics");
        assert_eq!(std::fs::read(game.join("dxgi.dll")).unwrap(), b"theirs");
        std::fs::remove_file(game.join("dxgi.dll")).unwrap();
        // what a program writes into its settings doesn't make them somebody else's, a program of somebody else's does
        let set = [f("dxgi.dll", &a), f("OptiScaler.ini", &b)];
        put(&data, "sp.graphics", &set).unwrap();
        std::fs::remove_file(game.join("OptiScaler.ini")).unwrap();
        std::fs::write(game.join("OptiScaler.ini"), "changed in the game").unwrap();
        assert!(ours(&data, &game.join("OptiScaler.ini")) && other(&data, &set).is_none());
        std::fs::remove_file(game.join("dxgi.dll")).unwrap();
        std::fs::write(game.join("dxgi.dll"), "theirs").unwrap();
        assert!(!ours(&data, &game.join("OptiScaler.ini")));
        take(&data, "sp.graphics");
        assert_eq!(std::fs::read_dir(&game).unwrap().count(), 2);
    }

    #[test]
    fn a_changed_list_or_file_harms_nobody() {
        let d = tempfile::tempdir().unwrap();
        let (data, win) = (d.path().join("data"), d.path().join("game").join("Binaries").join("Win64"));
        for p in [&data, &win] { std::fs::create_dir_all(p).unwrap(); }
        // what somebody wrote into the list: other names, other places
        let others = [win.join("game.exe"), d.path().join("letter.ini"), d.path().join("dxgi.dll"), win.join("..").join("Win64").join("dxgi.dll")];
        for o in &others { std::fs::write(o, "theirs").unwrap(); }
        let list: Vec<Item> = others.iter().map(|p| Item { owner: "sp.graphics".into(), path: p.clone(), size: 6, sha256: sha(p).unwrap(), settings: true, folder: true }).collect();
        write(&data, &list).unwrap();
        take(&data, "sp.graphics");
        assert!(others.iter().all(|o| o.is_file()));
        std::fs::remove_file(win.join("dxgi.dll")).unwrap();
        // a program file that isn't the checked one doesn't get into the game
        std::fs::write(data.join("a"), "changed").unwrap();
        let f = File { to: win.join("dxgi.dll"), from: data.join("a"), settings: false, sha: Some("00") };
        assert!(put(&data, "sp.graphics", &[f]).is_err() && !win.join("dxgi.dll").exists());
    }
}
