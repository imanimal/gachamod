//! The mod loader gachamod sets up for Neverness to Everness. The game turns `.pak` files away that its studio didn't sign; this
//! turns that check off while the game runs. Two files beside the game's exe: UniversalSigBypasser.asi (rm-NoobInCoding, CC BY-NC
//! 4.0, source read at fa94504) and Ultimate ASI Loader (ThirteenAG, MIT), which the game loads as Windows' version.dll, or as
//! dsound.dll in the copy for mainland China, and which loads the first.
//!
//! A program in the game can cost the player's account, so nothing is loaded or written before a yes to that warning
//! (src/screens/settings/PakLoader.tsx). gachamod takes exactly the files that were read here (by their sha256), from their
//! authors' release pages, hides nothing from the game, and takes both out for a start without mods. Owner: LIBRARY area.
use super::{silverium::beside_exe, tool};
use crate::error::{Error, Result};
use std::io::Read;
use std::path::{Path, PathBuf};

struct Part { kept: &'static str, url: &'static str, zip_sha: &'static str, zip_len: u64, inside: &'static str, sha: &'static str, len: u64 }
const PARTS: [Part; 2] = [
    Part { kept: "loader.dll", url: "https://github.com/ThirteenAG/Ultimate-ASI-Loader/releases/download/v10.1.4/Ultimate-ASI-Loader-NoPDB_x64.zip",
        zip_sha: "d16e0fccf13b92c07baf41ef5b3394a085a03027f07186a1fc44085c574ca461", zip_len: 958_931, inside: "dinput8.dll",
        sha: "badc560e509eb3dc416b9c0aa9d17541ab297fb38d2fdfae52d9699d8c8aed1b", len: 2_568_424 },
    Part { kept: NAME_ASI, url: "https://github.com/rm-NoobInCoding/UniversalSigBypasser/releases/download/v1.2/SigBypasser_v1.2.zip",
        zip_sha: "c2a1f2d72aa2b7c5c47b1074d589c358d5a1bc5812cc48980af6ba57bbbfa344", zip_len: 265_637, inside: NAME_ASI,
        sha: "1374ac9e894e45e802f983958599b7c396b11d2cf8fac9b4556bac73d453798b", len: 42_496 },
];
const NAME_ASI: &str = "UniversalSigBypasser.asi";
/// Its name, as the player sees it.
pub(crate) const NAME: &str = "UniversalSigBypasser";
/// What the loader writes into the folder the game was started in.
const LOG: &str = "SigBypasser.log";
/// In gachamod's own folder: both files, and the folders they were put in, a line each (also for the uninstaller, src-setup
/// jobs.rs). More than one when the game has an HD and an FHD copy, or moved.
const FOLDER: &str = "nte-loader";
const WHERE: &str = "in-game.txt";

/// The setting that says the player wants it.
pub const SETTING: &str = "nte.loader";
pub fn on(db: &crate::db::Db, game: &str) -> bool { game == "nte" && db.setting(SETTING).ok().flatten().as_deref() == Some("1") }

fn is_part(at: &Path, p: &Part) -> bool { tool::is_it(at, p.len, p.sha) }
fn kept(data_dir: &Path) -> PathBuf { data_dir.join(FOLDER) }
fn places(data_dir: &Path) -> std::io::Result<Vec<PathBuf>> { tool::places(&kept(data_dir).join(WHERE)) }
fn note(data_dir: &Path, all: &[PathBuf]) -> std::io::Result<()> { tool::set_places(&kept(data_dir).join(WHERE), all) }

/// Both files are on this PC.
pub fn here(data_dir: &Path) -> bool { PARTS.iter().all(|p| is_part(&kept(data_dir).join(p.kept), p)) }

/// Load the files that aren't here yet. `progress`: bytes so far and in all.
pub async fn get(http: &reqwest::Client, data_dir: &Path, progress: impl Fn(u64, u64) + Send + Sync) -> Result<()> { get_these(http, data_dir, &PARTS, progress).await }
/// Only Ultimate ASI Loader, which the programs of mods need (code.rs), in Silver Palace too.
pub(super) async fn get_loader(http: &reqwest::Client, data_dir: &Path, so_far: impl Fn(u64) + Send + Sync) -> Result<()> { get_these(http, data_dir, &PARTS[..1], |n, _| so_far(n)).await }
pub(super) const LOADER_LEN: u64 = PARTS[0].zip_len;
/// The checked loader kept here.
pub(super) fn loader_bytes(data_dir: &Path) -> Option<Vec<u8>> {
    let b = std::fs::read(kept(data_dir).join(PARTS[0].kept)).ok()?;
    // tests bring one of their own
    (tool::sha(&b) == PARTS[0].sha || (cfg!(test) && b.starts_with(b"stand-in"))).then_some(b)
}
async fn get_these(http: &reqwest::Client, data_dir: &Path, parts: &[Part], progress: impl Fn(u64, u64) + Send + Sync) -> Result<()> {
    let dir = kept(data_dir);
    std::fs::create_dir_all(&dir)?;
    let missing: Vec<&Part> = parts.iter().filter(|p| !is_part(&dir.join(p.kept), p)).collect();
    let (all, mut done) = (missing.iter().map(|p| p.zip_len).sum::<u64>(), 0);
    for p in missing {
        let b = tool::load(http, p.url, p.inside, p.zip_len, p.zip_sha, |n| progress(done + n, all)).await?;
        done += p.zip_len;
        crate::xxmi::write_atomic(&dir.join(p.kept), &unpack(p, &b)?)?;
    }
    Ok(())
}

fn unpack(p: &Part, zip: &[u8]) -> Result<Vec<u8>> {
    let other = || tool::not_it(p.inside);
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(zip)).map_err(|_| other())?;
    let mut out = Vec::with_capacity(p.len as usize);
    z.by_name(p.inside).map_err(|_| other())?.take(p.len + 1).read_to_end(&mut out)?;
    if tool::sha(&out) == p.sha { Ok(out) } else { Err(other()) }
}

/// The two files' names in the game. The copy for mainland China takes another of Windows' libraries (`NTELauncher.exe`).
pub(super) fn names(top: &Path) -> [&'static str; 2] { [if top.join("NTELauncher.exe").is_file() { "dsound.dll" } else { "version.dll" }, NAME_ASI] }

/// Put both files beside the game's exe. Nothing when they are there. `top`: the game's folder, `project`: "HT" in it.
pub(super) fn place(data_dir: &Path, top: &Path, project: &Path) -> Result<()> {
    let win = beside_exe(project);
    for (name, p) in names(top).into_iter().zip(&PARTS) {
        let to = win.join(name);
        if is_part(&to, p) { continue; }
        if to.exists() { return Err(Error::detailed(Error::Invalid(format!("Another mod loader is in the game's folder already ({name}). Take it out with the app that put it there, then try again")), win.display())); }
        let from = kept(data_dir).join(p.kept);
        if !is_part(&from, p) { return Err(Error::NotSetUp("The mod loader's files aren't here anymore. An antivirus may have taken them. Press Play to load them again".into())); }
        // first where, then what: if gachamod is closed in between, the uninstaller still finds them
        let mut all = places(data_dir)?;
        if !all.contains(&win) { all.push(win.clone()); note(data_dir, &all)?; }
        crate::xxmi::write_atomic(&to, &std::fs::read(from)?)?;
    }
    Ok(())
}

/// Take out what `place` put anywhere: only these exact files, and only where gachamod noted it put them, since another app may
/// use the same two. How many the running game still holds.
pub(super) fn take_out(data_dir: &Path) -> u32 {
    let (mut held, mut left) = (0, Vec::new());
    let Ok(all) = places(data_dir) else { return 1 };
    for win in all {
        let n = [("version.dll", &PARTS[0]), ("dsound.dll", &PARTS[0]), (NAME_ASI, &PARTS[1])].into_iter().filter(|(name, p)| { let at = win.join(name); is_part(&at, p) && std::fs::remove_file(at).is_err() }).count() as u32;
        if n > 0 { held += n; left.push(win); } else { let _ = std::fs::remove_file(win.join(LOG)); }
    }
    let _ = note(data_dir, &left);
    held
}

/// Where its log can be: beside the exe, or where a launcher started the game from.
fn logs(top: &Path, project: &Path) -> Vec<PathBuf> { [beside_exe(project), project.to_path_buf(), project.parent().unwrap_or(top).to_path_buf(), top.to_path_buf(), top.join("NTEGlobal")].iter().map(|d| d.join(LOG)).collect() }

/// What it said since the last `forget`: true once the check is off, false when it doesn't know this version of the game.
pub(super) fn says(top: &Path, project: &Path) -> Option<bool> {
    logs(top, project).iter().filter_map(|l| std::fs::read_to_string(l).ok()).find_map(|t| t.lines().rev().find_map(|l| {
        if l.contains("Patch applied") { Some(true) } else if l.contains("Pattern not found") || l.contains("Failed to patch") || l.contains("Wrong jump") { Some(false) } else { None }
    }))
}
/// Before a start: an old answer says nothing about this one.
pub(super) fn forget(top: &Path, project: &Path) { for l in logs(top, project) { let _ = std::fs::remove_file(l); } }

/// What to tell the player after a start with it. None: nothing to say.
pub fn line(says: Option<bool>) -> Option<&'static str> {
    (says == Some(false)).then_some("The mod loader doesn't know this version of the game yet, so your mods don't show. Use Play without mods until gachamod has a newer one")
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    #[test]
    fn a_start_says_how_it_went() {
        assert!(line(Some(true)).is_none() && line(None).is_none());
        assert!(line(Some(false)).unwrap().contains("doesn't know this version"));
    }
    #[test]
    fn a_file_that_isnt_the_checked_one_is_refused() { assert!(unpack(&PARTS[1], b"PK not it").is_err()); }

    /// The two real packages, from their authors' pages (1.2 MB): in and out of a made-up game folder.
    #[tokio::test]
    #[ignore]
    async fn the_loaders_files_go_in_and_out() {
        let d = std::env::temp_dir().join(format!("gachamod-sigcheck-{}", std::process::id()));
        let (data, top) = (d.join("data"), d.join("game"));
        let ht = top.join("Client/WindowsNoEditor/HT");
        std::fs::create_dir_all(beside_exe(&ht)).unwrap();
        assert!(place(&data, &top, &ht).is_err() && !here(&data));
        get(&crate::http_client().unwrap(), &data, |_, _| {}).await.unwrap();
        assert!(here(&data));
        place(&data, &top, &ht).unwrap();
        place(&data, &top, &ht).unwrap();
        assert_eq!(super::super::loader(&ht), Some(super::super::Loader::InGame(NAME.into())));
        assert_eq!(take_out(&data), 0);
        assert!(std::fs::read_dir(beside_exe(&ht)).unwrap().next().is_none());
        // somebody else's version.dll stays, and theirs of the same kind too
        std::fs::write(beside_exe(&ht).join("version.dll"), b"theirs").unwrap();
        assert!(place(&data, &top, &ht).is_err());
        take_out(&data);
        assert!(beside_exe(&ht).join("version.dll").is_file());
        std::fs::remove_file(beside_exe(&ht).join("version.dll")).unwrap();
        // two copies of the game, the second for mainland China: out of both
        let hd = top.join("hd/WindowsNoEditor/HT");
        std::fs::create_dir_all(beside_exe(&hd)).unwrap();
        place(&data, &top, &ht).unwrap();
        std::fs::write(top.join("NTELauncher.exe"), b"").unwrap();
        place(&data, &top, &hd).unwrap();
        assert!(beside_exe(&hd).join("dsound.dll").is_file());
        assert_eq!((take_out(&data), places(&data).unwrap().len()), (0, 0));
        for p in [&ht, &hd] { assert!(std::fs::read_dir(beside_exe(p)).unwrap().next().is_none()); }
        std::fs::remove_dir_all(&d).unwrap();
    }
}
