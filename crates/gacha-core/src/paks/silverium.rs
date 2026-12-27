//! Silverium inside gachamod: mods of Silver Palace go on and off while the game runs. Its part in the game is a program file
//! (`SilveriumRuntime.asi`, CC0, github.com/Three2001/Silverium---open-source) that the game loads through a stand-in for Windows'
//! winmm.dll (Ultimate ASI Loader, MIT, github.com/ThirteenAG/Ultimate-ASI-Loader). It loads the mods in
//! `Binaries\Win64\SilveriumMods` when the game starts, and loads or drops one when a pipe tells it to. gachamod's build of it (`OWN`) also
//! says who the player plays and whose models are drawn.
//!
//! Off until the player turns it on (src/screens/settings/Silverium.tsx). gachamod loads exactly the files that were read and checked here (by
//! their sha256), hides nothing from the anti-cheat, asks for no antivirus exclusion, and takes both files out again when it is
//! turned off. Owner: LIBRARY area.
use super::{tool, tool::Away, Kept, Swap};
use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

/// Silverium 2.1.0's own copies, at the version that was read.
const FROM: &str = "https://raw.githubusercontent.com/Three2001/Silverium---open-source/8f6b408da30ef242e4e17324e29ab1f7e3008c0f/resources/runtime/";
struct Part { name: &'static str, sha256: &'static str, size: u64 }
const PARTS: [Part; 2] = [
    Part { name: "winmm.dll", sha256: "c4248c3cf49f2647d15a32d546cd30bfb5f572e5c95c80e62b0389baf8920d68", size: 7_920_488 },
    Part { name: RUNTIME, sha256: "5ef5c363c0a0b58ffb5ee8dc502664e3efd5c3d41c7e6ac39115286482580ff3", size: 679_424 },
];
const RUNTIME: &str = "SilveriumRuntime.asi";
/// The same runtime with one question more, who the player plays and who is drawn (`who_plays`), which goes in instead of it and under its
/// name. With its source in third-party/silverium. A changed one gets another name here, since the gachamods that are out look for this one,
/// and this one goes to `OLDER` (and its size into src-setup jobs.rs): it is in players' games by then.
const OWN: Part = Part { name: "SilveriumRuntime-2.1.0-gachamod2.asi", sha256: "17e32bd023dcdf7a13012be9d3dd2850cef9770a22ba5b55279deb9c84d5c3de", size: 715_264 };
const OWN_URL: &str = "https://raw.githubusercontent.com/imanimal/gachamod/main/third-party/silverium/SilveriumRuntime-2.1.0-gachamod2.asi";
/// The ones before it. The first can't say who is drawn.
const OLDER: [Part; 1] = [Part { name: "SilveriumRuntime-2.1.0-gachamod1.asi", sha256: "4be991a29d2346f45643d2cc693794a2b3e6d9a98051584538964b214057010f", size: 683_520 }];
/// The runtime's settings, which have to be there: without them it throws an exception nobody catches, and the game crashes a second
/// after its start (2026-12-24). The two places in the game it looks for are the ones Silverium's own app writes here.
const SETTINGS: &str = "SilveriumPatterns.json";
fn settings() -> Vec<u8> {
    let nothing = ["90"; 27].join(" ");
    serde_json::to_vec_pretty(&json!({
        "schemaVersion": 3, "gameVersion": "1.0.1.11+", "updatedAt": "2026-12-17T07:25:00Z", "enableHeuristicFallback": true, "pakMountOrderBase": 10500, "modStagingDir": "",
        "targets": [
            { "id": "fpak_sig", "action": "patch", "offset": 0, "patchHex": "B0 01 C3",
              "patterns": ["40 55 53 56 57 41 56 41 57 48 8D 6C 24 D1 48 81 EC 88 00 00 00 48 8B 05 ? ? ? ? 48 33 C4 48 89 45 17 83 39 00 49 8B F8 4C 8B F1 75 ?"] },
            { "id": "iostore_sig", "action": "patch", "offset": 10, "patchHex": nothing,
              "patterns": ["49 8B 07 48 3B 85 ? ? ? ? 75 ? 49 8B 47 08 48 3B 85 ? ? ? ? 75 ? 41 8B 47 10 3B 85 ? ? ? ? 75 ?"] },
        ],
    })).unwrap_or_default()
}
/// What the runtime writes beside itself.
const WRITES: [&str; 2] = ["SilveriumRuntime.log", "SilveriumRuntime.json"];
/// Which of the two gachamod put there. One that Silverium's own app put there stays when this is turned off.
const OURS: &str = "gachamod-silverium.json";
/// Where they were put, in gachamod's own folder.
const WHERE: &str = "in-game.txt";
const PIPE: &str = r"\\.\pipe\silverium-studio";

/// The setting that turns it on.
pub fn setting(game: &str) -> String { format!("{game}.silverium") }
pub fn on(db: &crate::db::Db, game: &str) -> bool { game == "sp" && db.setting(&setting(game)).ok().flatten().as_deref() == Some("1") }

/// Beside the game's exe, from the project's folder.
pub(super) fn beside_exe(game_dir: &Path) -> PathBuf { game_dir.join("Binaries").join("Win64") }
/// Where it looks for mods.
pub(super) const MODS: &str = "SilveriumMods";
pub(super) fn mods_dir(game_dir: &Path) -> PathBuf { beside_exe(game_dir).join(MODS) }

fn is_part(at: &Path, p: &Part) -> bool { tool::is_it(at, p.size, p.sha256) }
/// The one from Silverium, or a build of gachamod's.
fn is_known(at: &Path, p: &Part) -> bool { is_part(at, p) || (p.name == RUNTIME && (is_part(at, &OWN) || OLDER.iter().any(|o| is_part(at, o)))) }

fn kept(data_dir: &Path) -> PathBuf { data_dir.join("silverium") }
/// Both files are on this PC.
pub fn here(data_dir: &Path) -> bool { PARTS.iter().all(|p| is_part(&kept(data_dir).join(p.name), p)) }
/// gachamod's build of the runtime, when it is on this PC.
fn own(data_dir: &Path) -> Option<PathBuf> { Some(kept(data_dir).join(OWN.name)).filter(|at| is_part(at, &OWN)) }
/// The game gets the runtime that says who is played, from the next start on.
pub(super) fn tells_who_soon(data_dir: &Path) -> bool { own(data_dir).is_some() }

/// Load the two files if they aren't here yet. `progress`: bytes so far and in all.
pub async fn get(http: &reqwest::Client, data_dir: &Path, progress: impl Fn(u64, u64) + Send + Sync) -> Result<()> {
    let dir = kept(data_dir);
    std::fs::create_dir_all(&dir)?;
    let missing: Vec<&Part> = PARTS.iter().filter(|p| !is_part(&dir.join(p.name), p)).collect();
    let (all, mut done) = (missing.iter().map(|p| p.size).sum::<u64>(), 0);
    for p in missing {
        let b = tool::load(http, &format!("{FROM}{}", p.name), p.name, p.size, p.sha256, |n| progress(done + n, all)).await?;
        done += p.size;
        crate::xxmi::write_atomic(&dir.join(p.name), &b)?;
    }
    if own(data_dir).is_none() {
        // Silverium's own switches mods just the same
        match load_own(http).await {
            Ok(b) => {
                crate::xxmi::write_atomic(&dir.join(OWN.name), &b)?;
                for o in &OLDER { let _ = std::fs::remove_file(dir.join(o.name)); }
            }
            Err(e) => crate::logs::info(format!("Silverium's own runtime goes in, gachamod's couldn't be loaded: {e}")),
        }
    }
    Ok(())
}
async fn load_own(http: &reqwest::Client) -> Result<Vec<u8>> {
    // a gachamod run from its source has it in there
    #[cfg(debug_assertions)]
    if let Some(b) = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../third-party/silverium").join(OWN.name)).ok().filter(|b| tool::sha(b) == OWN.sha256) { return Ok(b); }
    // asked at a start of the game, which doesn't wait long for it
    tokio::time::timeout(Duration::from_secs(8), tool::load(http, OWN_URL, OWN.name, OWN.size, OWN.sha256, |_| {})).await.unwrap_or_else(|_| Err(Error::Invalid("it took too long".into())))
}

/// Another mod loader in the game's folder, by name. Two of them in one game is one too many. Another version of either file
/// counts: its own app put it there, so it isn't gachamod's to write over.
pub fn other(game_dir: &Path) -> Option<String> {
    let win = beside_exe(game_dir);
    for (file, name) in [("everlight.asi", "Aurora"), ("aurora.asi", "Aurora"), ("universalsigbypasser.asi", "UniversalSigBypasser")] {
        if win.join(file).is_file() { return Some(name.into()); }
    }
    PARTS.iter().find(|p| { let at = win.join(p.name); at.is_file() && !is_known(&at, p) }).map(|p| p.name.to_string())
}

#[derive(Default, Serialize, Deserialize)]
struct Ours { files: Vec<String> }
fn ours(game_dir: &Path) -> Ours { std::fs::read(mods_dir(game_dir).join(OURS)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }

/// Put both files and the runtime's settings beside the game's exe. Nothing when they are there.
pub fn place(data_dir: &Path, game_dir: &Path) -> Result<()> {
    if let Some(name) = other(game_dir) {
        return Err(Error::detailed(Error::Invalid(format!("Another mod loader is in the game's folder already ({name}). Take it out with the app that put it there, then try again")), beside_exe(game_dir).display()));
    }
    let win = beside_exe(game_dir);
    let mut mine: Ours = crate::xxmi::read_own(&mods_dir(game_dir).join(OURS))?;
    for p in &PARTS {
        let to = win.join(p.name);
        let own = own(data_dir).filter(|_| p.name == RUNTIME);
        // gachamod's build takes the place of the original or an older one only where gachamod put that
        if is_known(&to, p) && (own.is_none() || is_part(&to, &OWN) || !mine.files.iter().any(|f| f == p.name)) { continue; }
        let from = own.unwrap_or_else(|| kept(data_dir).join(p.name));
        if !is_known(&from, p) { return Err(Error::NotSetUp("Silverium's files are gone. An antivirus may have taken them".into())); }
        if !mine.files.iter().any(|f| f == p.name) {
            // noted first: if gachamod is closed in between, it still knows the file is its own
            mine.files.push(p.name.into());
            std::fs::create_dir_all(mods_dir(game_dir))?;
            crate::xxmi::write_atomic(&mods_dir(game_dir).join(OURS), &serde_json::to_vec_pretty(&mine)?)?;
        }
        crate::xxmi::write_atomic(&to, &std::fs::read(from)?)?;
    }
    // Silverium's own app may have newer ones there
    if !win.join(SETTINGS).is_file() {
        if !mine.files.iter().any(|f| f == SETTINGS) {
            mine.files.push(SETTINGS.into());
            std::fs::create_dir_all(mods_dir(game_dir))?;
            crate::xxmi::write_atomic(&mods_dir(game_dir).join(OURS), &serde_json::to_vec_pretty(&mine)?)?;
        }
        crate::xxmi::write_atomic(&win.join(SETTINGS), &settings())?;
    }
    // for the uninstaller (src-setup jobs.rs): nothing else would take them out once gachamod is gone
    let _ = std::fs::write(kept(data_dir).join(WHERE), win.to_string_lossy().as_bytes());
    Ok(())
}

/// Take out what `place` put there. How many files the running game still holds.
pub(super) fn take_out(game_dir: &Path) -> u32 {
    let (win, dir) = (beside_exe(game_dir), mods_dir(game_dir));
    let mut mine = ours(game_dir);
    if mine.files.is_empty() { return 0; }
    mine.files.retain(|f| {
        if f == SETTINGS { let at = win.join(SETTINGS); return std::fs::read(&at).is_ok_and(|b| b == settings()) && std::fs::remove_file(at).is_err(); }
        let Some(p) = PARTS.iter().find(|p| p.name == f) else { return false };
        let at = win.join(p.name);
        // changed since: Silverium's own app updated it
        is_known(&at, p) && std::fs::remove_file(at).is_err()
    });
    if mine.files.is_empty() {
        // a runtime that stays keeps what it wrote
        if !win.join(PARTS[1].name).exists() { for w in WRITES { let _ = std::fs::remove_file(win.join(w)); } }
        let _ = std::fs::remove_file(dir.join(OURS));
        // stays when somebody else's mods are in it
        let _ = std::fs::remove_dir(&dir);
    } else if let Ok(b) = serde_json::to_vec_pretty(&mine) { let _ = crate::xxmi::write_atomic(&dir.join(OURS), &b); }
    mine.files.len() as u32
}

/// Both files and the settings are there, by their size.
pub(super) fn whole(game_dir: &Path) -> bool {
    let win = beside_exe(game_dir);
    win.join(SETTINGS).is_file() && PARTS.iter().all(|p| std::fs::metadata(win.join(p.name)).is_ok_and(|m| m.len() == p.size || (p.name == RUNTIME && (m.len() == OWN.size || OLDER.iter().any(|o| m.len() == o.size)))))
}

// ── the running game ──

/// Mods switch in the game that runs now, as far as the last look says.
static LIVE: AtomicBool = AtomicBool::new(false);
pub(super) fn live() -> bool { LIVE.load(Ordering::Relaxed) }

fn ask(what: Value, wait: Duration) -> std::result::Result<Value, String> { tool::ask(PIPE, what.to_string(), wait) }

/// The runtime in the running game, ready to switch mods.
pub(crate) struct Game { pub version: String }

/// Find it in one of these processes (the game's).
pub(super) fn connect(pids: &[u32], patience: Duration) -> std::result::Result<Game, Away> {
    if pids.is_empty() { LIVE.store(false, Ordering::Relaxed); return Err(Away::NotThere); }
    let found = tool::greet(patience, &|wait| ask(json!({ "cmd": "status" }), wait), &|v| {
        if v["ok"] != json!(true) || !v["pid"].as_u64().is_some_and(|p| pids.contains(&(p as u32))) { return None; }
        Some(v["pakPlatformReady"] == json!(true) && v["unmountReady"] == json!(true))
    }).map(|v| Game { version: v["runtimeVersion"].as_str().unwrap_or_default().to_string() });
    // busy isn't gone
    if !matches!(found, Err(Away::Busy)) { LIVE.store(found.is_ok(), Ordering::Relaxed); }
    found
}

// ── who the player plays ──

/// What the player moves in one of these processes (the game's) and whose models it wears, as "SPCharacter (Firtho)". Empty: nobody. None: no
/// answer, which says nothing about who is there. Only gachamod's build of the runtime has this question.
pub(super) fn who_plays(pids: &[u32]) -> Option<super::Seen> { who_on(PIPE, pids) }
pub(super) fn who_on(pipe: &str, pids: &[u32]) -> Option<super::Seen> {
    let v = tool::ask(pipe, json!({ "cmd": "who" }).to_string(), Duration::from_millis(1500)).ok()?;
    if let Some(why) = v["error"].as_str() {
        // once for each reason: it is asked every second
        static SAID: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
        if SAID.lock().unwrap_or_else(|e| e.into_inner()).insert(why.into()) { crate::logs::info(format!("sp: no word on who is played: {why}")); }
    }
    Some(super::Seen { moves: who_in(&v, pids)?, drawn: drawn_in(&v) })
}
/// The heroes the game draws now, by the models it said (`drawn`, the most prominent first). None: this runtime can't say.
fn drawn_in(v: &Value) -> Option<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for h in v["drawn"].as_array()?.iter().filter_map(Value::as_str).filter_map(hero) { if !out.iter().any(|o| o.eq_ignore_ascii_case(h)) { out.push(h.into()); } }
    Some(out)
}
pub(super) fn who_in(v: &Value, pids: &[u32]) -> Option<String> {
    if v["ok"] != json!(true) || !v["pid"].as_u64().is_some_and(|p| pids.contains(&(p as u32))) { return None; }
    let class = v["class"].as_str()?;
    let meshes: Vec<&str> = v["meshes"].as_array()?.iter().filter_map(Value::as_str).collect();
    // each part of a character is a model of its own, and somebody else's may hang on it: the one with the most parts counts first
    let mut worn: Vec<(&str, usize)> = Vec::new();
    for name in meshes.iter().filter_map(|m| hero(m)) {
        match worn.iter_mut().find(|w| w.0.eq_ignore_ascii_case(name)) { Some(w) => w.1 += 1, None => worn.push((name, 1)) }
    }
    worn.sort_by_key(|w| std::cmp::Reverse(w.1));
    if !worn.is_empty() { return Some(format!("{class} ({})", worn.iter().map(|w| w.0).collect::<Vec<_>>().join(", "))); }
    // for gachamod.log: what there was instead
    Some(if meshes.is_empty() { class.into() } else { format!("{class} [{}]", meshes[..meshes.len().min(3)].join(", ")) })
}
/// Every hero's models are in a folder with the hero's name: "/Game/ArtRes/CharRes/Hero/Firtho/Default/Role/Meshes/...".
fn hero(mesh: &str) -> Option<&str> {
    let mut parts = mesh.split('/').skip_while(|p| !p.eq_ignore_ascii_case("CharRes")).skip(1);
    parts.next().filter(|p| p.eq_ignore_ascii_case("Hero")).and_then(|_| parts.next()).filter(|n| !n.is_empty())
}
/// The names in `who_plays`' answer, the likeliest first.
pub(super) fn heroes_in(said: &str) -> impl Iterator<Item = &str> { said.split_once(" (").and_then(|(_, n)| n.strip_suffix(')')).into_iter().flat_map(|n| n.split(", ")) }

fn done(v: std::result::Result<Value, String>) -> std::result::Result<(), Kept> {
    match v { Ok(v) if v["ok"] == json!(true) => Ok(()), Ok(v) => Err(v["error"].as_str().unwrap_or("refused").into()), Err(e) => Err(e.into()) }
}
fn slashes(p: &Path) -> String { p.to_string_lossy().replace('\\', "/") }

impl Swap for Game {
    fn mounted(&self) -> std::result::Result<Vec<String>, Kept> {
        let v = ask(json!({ "cmd": "list_mounted" }), Duration::from_secs(4))?;
        Ok(v["paks"].as_array().ok_or("no list")?.iter().filter_map(|p| p["path"].as_str()).map(|p| p.replace('\\', "/").to_lowercase()).collect())
    }
    fn add(&self, pak: &Path) -> std::result::Result<(), Kept> { super::under_way("sp", None); done(ask(json!({ "cmd": "mount_hot", "pakPath": slashes(pak), "refresh": false }), Duration::from_secs(14))) }
    fn drop(&self, pak: &Path) -> std::result::Result<(), Kept> { super::under_way("sp", None); done(ask(json!({ "cmd": "unmount_hot", "pakPath": slashes(pak), "refresh": false }), Duration::from_secs(14))) }
    fn show(&self) -> std::result::Result<(), Kept> { done(ask(json!({ "cmd": "refresh_live" }), Duration::from_secs(20))) }
    fn version(&self) -> String { self.version.clone() }
}
