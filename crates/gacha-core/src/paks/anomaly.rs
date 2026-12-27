//! Anomaly inside gachamod: mods of Neverness to Everness go on and off while the game runs. Its part in the game
//! (github.com/AnomalyNTE/Anomaly, AGPL-3.0) is `Anomaly.Core.dll`, which the game loads through a stand-in for Windows' dwmapi.dll
//! beside its exe. It loads the sets of a folder it is told, drops or loads one when it goes off or on in its settings, and its
//! plugin "Mod Manager" draws what changed again.
//!
//! Anomaly is mostly a tool for cheats, 49 plugins of them. gachamod brings one of the plugins, that one, and of the core's own parts
//! only what loading mods needs (`FEATURES`): with the profile as it comes, the core also hooks the game's fights, without any
//! plugin. Only the way in that Windows itself offers is used, a library beside the exe: Anomaly's launcher can also push the core into the
//! running game past the anti-cheat, and gachamod doesn't bring or do that. The files are the ones that were read here (by
//! their sha256), loaded from the author's release page after the player's yes, and the plugin with
//! gachamod's changes from gachamod's own page (`OWN`). Nothing of Anomaly's code is in gachamod: it writes the settings and asks the pipe
//! that its manual describes. Owner: LIBRARY area.
use super::{silverium::beside_exe, stamp, tool, tool::Away, Kept, Stamp, Swap};
use crate::error::{Error, Result};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{fence, AtomicBool, AtomicU32, AtomicU64, AtomicU8, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const VERSION: &str = "3.2.1";
const ZIP: &str = "https://github.com/AnomalyNTE/Anomaly/releases/download/v3.2.1/Anomaly-3.2.1-runtime.zip";
const ZIP_LEN: u64 = 31_377_054;
const ZIP_SHA: &str = "624266993f7115c8565a9f766045003057cb03bb7a124d409b2592daa2d20ff7";

/// `at`: in the package, and from the folder with the game's exe. `zh`: only for its window in Chinese.
struct Part { at: &'static str, len: u64, sha: &'static str, zh: bool }
const fn part(at: &'static str, len: u64, sha: &'static str) -> Part { Part { at, len, sha, zh: false } }
const fn zh(at: &'static str, len: u64, sha: &'static str) -> Part { Part { at, len, sha, zh: true } }
/// What the game loads first goes in last, so it never finds half of the rest.
const PARTS: [Part; 14] = [
    part("Anomaly/Anomaly.Core.dll", 5_956_608, "0b7b2451ad04b3cea24bff18565aad64647b494c9580c59d8224459d4c7396a8"),
    part(PROFILE, 47_706, "01e4cf15691f327cfe65fffaf6cece8ac3a5c44a51e6b8ebf9a6e01ab6f606c6"),
    part(PLUGIN, 442_368, "0a5393387947badd5f818a4dd134f8d5e651fc79d314e39002aa96a3e6e3c8be"),
    part("Anomaly/plugins/ModManager/manifest.json", 1_966, "56fcd6bbe9198ae48023b1dc4ac67525dbb4fdc0551c896672e1b08e293d84f7"),
    part("Anomaly/plugins/ModManager/profile/compatibility.profile.json", 12_895, "90a5be265ad4471ccb3b9a60afb55883a8c676a0698662f383785aeef72b89bf"),
    // its notes for the first start, which the player answers in the game
    part("Anomaly/notices/first-run.en-US.md", 1_456, "d12382cec756e5679b04cb8019ca16933a68417cf06b5b1522cd8f3c3d95c2ef"),
    // says that it looks for no newer game data online
    part("Anomaly/repository.json", 326, "0a26611394872a21c27d8cecff6b8511838ef3e38d668d220fafe049eb37b8a3"),
    zh("Anomaly/notices/first-run.zh-CN.md", 1_307, "72c1142466902120ed4a9a3e4da7f8b6deb024873ab03aea05aff8aee8528474"),
    zh("Anomaly/locales/host/zh-CN.json", 43_350, "932dc447853308aed1f6791cf76396eb47bc29d22e1a42470cacfcf4c83bf6a6"),
    zh("Anomaly/plugins/ModManager/locales/zh-CN.json", 3_166, "2802a6661c83bf40c6e0a6cbe77c95c2552df9b5e67911b116a90d558ae77ce8"),
    zh("Anomaly/plugins/ModManager/assets/mod-groups.json", 2_000, "2c4a7b9666c6446f0a9e30aee2efaddeb411d7ff88746e14b9a61748fa6d0fbd"),
    zh("Anomaly/assets/fonts/NotoSansCJKsc-Regular.ttf", 16_437_364, "2c76254f6fc379fddfce0a7e84fb5385bb135d3e399294f6eeb6680d0365b74b"),
    // stays in gachamod's folder, with the files it is about
    Part { at: "LICENSE", len: 35_184, sha: "6f1e622c82a380075843bb084a7ec3b1f1d12a4a02526d75e78b0924a860aa75", zh: false },
    part(ENTRY, 56_832, "09d32722dc1a4b098215e2b8a4071bb5e2b479eec5b797a4b43a0f12a57a752a"),
];
const PLUGIN: &str = "Anomaly/plugins/ModManager/plugin.dll";
/// The same plugin with gachamod's changes, which goes in instead of it: Anomaly's own can't draw every character again (Zero (F)), nor say
/// how it went. A work of its own under Anomaly's licence, with its source, in third-party/anomaly. A changed one gets another name, since
/// the gachamods that are out look for theirs.
struct Own { name: &'static str, len: u64, sha: &'static str }
const OWN_FROM: &str = "https://raw.githubusercontent.com/imanimal/gachamod/main/third-party/anomaly/";
/// The one that goes in, and before it the ones that players have. Those still draw every character, so they do until the new one is here.
const OWN: [Own; 2] = [
    // says who is drawn too (`drawn_in`)
    Own { name: "mod-manager-3.2.1-gachamod2.dll", len: 480_768, sha: "ce7efb91bbfe3ca57248a536090f071fa57dea619ac10c8bb235b8fd7716242e" },
    Own { name: "mod-manager-3.2.1-gachamod1.dll", len: 451_584, sha: "01b7d9794a8da730037a9c584b8e484fb89d3810d3d755da8a11dcb2d451eefb" },
];
const ENTRY: &str = "dwmapi.dll";
const LICENSE: &str = "LICENSE";
/// Its profile of the game. It stays in gachamod's folder: the game only gets the one with what mods need (`mods_only`). If Anomaly couldn't
/// read that, it would fall back to this one, fights and all.
const PROFILE: &str = "Anomaly/profiles/nte/nte-current.json";
/// What the game gets of the package.
fn for_the_game(chinese: bool) -> impl Iterator<Item = &'static Part> { PARTS.iter().filter(move |p| p.at != LICENSE && p.at != PROFILE && (chinese || !p.zh)) }
const HOME: &str = "Anomaly";
/// The parts of the core that loading and drawing mods needs, by the names its profile gives them. Everything else in there (fights, skills,
/// teleport, walking by itself, picking up, enemies through walls, buttons in the game's menus) finds nothing to hold on to and stays off.
const FEATURES: [&str; 9] = ["ue5.framework", "ue5.world", "ue5.names", "ue5.objects", "ue5.object-find", "ue5.process-event", "nte.session", "nte.player", "ue5.pak"];
/// In its folder in the game: gachamod made it, with this dwmapi.dll beside it.
const OURS: &str = "gachamod.json";
/// In gachamod's own folder: the files, the sets that are on, the player's answers in Anomaly's window, and where it all was put.
const FOLDER: &str = "anomaly";
const MODS: &str = "mods";
const ANSWERS: &str = "platform-settings.json";
const WHERE: &str = "in-game.txt";

/// The setting that turns it on.
pub const SETTING: &str = "nte.anomaly";
pub fn on(db: &crate::db::Db, game: &str) -> bool { game == "nte" && db.setting(SETTING).ok().flatten().as_deref() == Some("1") }

fn kept(data_dir: &Path) -> PathBuf { data_dir.join(FOLDER) }
/// Where the sets that are on are, for Anomaly. Not in the game's folder: the game itself would look at them when it starts, and turn
/// them away.
pub(super) fn mods_dir(data_dir: &Path) -> PathBuf { kept(data_dir).join(MODS) }
fn is_part(at: &Path, p: &Part) -> bool { tool::is_it(at, p.len, p.sha) }

impl Own {
    fn is(&self, at: &Path) -> bool { tool::is_it(at, self.len, self.sha) }
}
/// gachamod's build of the plugin, the newest that is on this PC, and where.
fn own(data_dir: &Path) -> Option<(&'static Own, PathBuf)> { OWN.iter().map(|o| (o, kept(data_dir).join(o.name))).find(|(o, at)| o.is(at)) }
/// The game gets the plugin that can draw every character again, from the next start on.
pub(super) fn draws_all_soon(data_dir: &Path) -> bool { own(data_dir).is_some() }
/// The running game has it, as far as the last look says.
static DRAWS_ALL: AtomicBool = AtomicBool::new(false);
pub(super) fn draws_all() -> bool { DRAWS_ALL.load(Ordering::Relaxed) }

/// Whether the characters of a switch were drawn again: gachamod's plugin writes a line for each time (`redraw_of`). The core keeps what
/// plugins say in this file only.
struct Drawn { log: PathBuf, from: u64 }
impl Drawn {
    fn from_now(win: &Path) -> Drawn {
        let log = win.join(HOME).join("logs").join("anomaly-runtime.jsonl");
        Drawn { from: std::fs::metadata(&log).map_or(0, |m| m.len()), log }
    }
    /// None: not a word in all that time. gachamod.log gets the lines, they say why not.
    fn wait(&self, patience: Duration) -> Option<bool> {
        let since = Instant::now();
        loop {
            // it begins a new file at 8 MB
            let from = if std::fs::metadata(&self.log).is_ok_and(|m| m.len() < self.from) { 0 } else { self.from };
            let mut new = Vec::new();
            let _ = std::fs::File::open(&self.log).and_then(|mut f| { std::io::Seek::seek(&mut f, std::io::SeekFrom::Start(from))?; f.read_to_end(&mut new) });
            let new = String::from_utf8_lossy(&new);
            let drawn = redraw_of(&new);
            if drawn.is_some() || since.elapsed() >= patience {
                for l in new.lines().filter_map(|l| l.split("refresh=").nth(1)) { crate::logs::info(format!("Anomaly drew again: {}", l.split("\",\"").next().unwrap_or(l))); }
                if drawn.is_none() { crate::logs::info("Anomaly: no word on drawing the characters again"); }
                return drawn;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}
/// The last word on it in these lines of its log. A character that isn't in the world gets the mod with its next look, and "Partial" drew
/// all but some parts, or all but some characters ("not-drawn").
pub(super) fn redraw_of(log: &str) -> Option<bool> {
    let last = log.lines().rev().find_map(|l| l.split("refresh=").nth(1))?;
    let how = last.split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or_default();
    Some(["Updated", "Partial", "NotResident"].contains(&how) && !last.contains("not-drawn"))
}

/// What a change takes the game: a look at everything with the redraw, and once in a run each new set is read whole. Measured on the
/// owner's PC on 2026-12-25: 4.3 s for 488 MB, 12 s for 1.3 GB, 0.4 to 1 s to draw again.
const LOOK: Duration = Duration::from_millis(1200);
/// Milliseconds for each MB, here so far. It follows how long the last ones took.
static PER_MB: Mutex<f64> = Mutex::new(9.0);
/// The sets each run of the game has read.
static READ: Mutex<BTreeSet<(u32, String)>> = Mutex::new(BTreeSet::new());
pub(super) fn takes(mb: f64) -> Duration { LOOK + Duration::from_secs_f64(mb * *PER_MB.lock().unwrap_or_else(|e| e.into_inner()) / 1000.0) }
pub(super) fn took(mb: f64, time: Duration) {
    // a small one says nothing about the disk
    if mb < 30.0 { return; }
    let mut per = PER_MB.lock().unwrap_or_else(|e| e.into_inner());
    *per = ((*per + time.saturating_sub(LOOK).as_secs_f64() * 1000.0 / mb) / 2.0).clamp(1.0, 80.0);
}

/// Its files are on this PC.
pub fn here(data_dir: &Path) -> bool { PARTS.iter().all(|p| is_part(&kept(data_dir).join(p.at), p)) }

/// Load the package if its files aren't here yet, and keep only the ones above. `progress`: bytes so far and in all.
pub async fn get(http: &reqwest::Client, data_dir: &Path, progress: impl Fn(u64, u64) + Send + Sync) -> Result<()> {
    if !here(data_dir) {
        let b = tool::load(http, ZIP, "Anomaly", ZIP_LEN, ZIP_SHA, |n| progress(n, ZIP_LEN)).await?;
        unpack(&b, &kept(data_dir))?;
    }
    let [new, before @ ..] = &OWN;
    if !new.is(&kept(data_dir).join(new.name)) {
        // the one before does it too but for who is on screen, and Anomaly's own for most characters
        match load_own(http, new).await {
            Ok(b) => crate::xxmi::write_atomic(&kept(data_dir).join(new.name), &b)?,
            Err(e) => {
                crate::logs::info(format!("{} goes in, gachamod's newest plugin couldn't be loaded: {e}", own(data_dir).map_or("Anomaly's own plugin", |(o, _)| o.name)));
                return Ok(());
            }
        }
    }
    for o in before { let _ = std::fs::remove_file(kept(data_dir).join(o.name)); }
    Ok(())
}
async fn load_own(http: &reqwest::Client, own: &Own) -> Result<Vec<u8>> {
    // a gachamod run from its source has it in there
    #[cfg(debug_assertions)]
    if let Some(b) = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../third-party/anomaly").join(own.name)).ok().filter(|b| tool::sha(b) == own.sha) { return Ok(b); }
    // asked at a start of the game, which doesn't wait long for it
    tokio::time::timeout(Duration::from_secs(8), tool::load(http, &format!("{OWN_FROM}{}", own.name), "Anomaly", own.len, own.sha, |_| {})).await.unwrap_or_else(|_| Err(Error::Invalid("it took too long".into())))
}
pub(super) fn unpack(zip: &[u8], to: &Path) -> Result<()> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(zip)).map_err(|_| tool::not_it("Anomaly"))?;
    for p in &PARTS {
        let mut b = Vec::with_capacity(p.len as usize);
        z.by_name(p.at).map_err(|_| tool::not_it(p.at))?.take(p.len + 1).read_to_end(&mut b)?;
        if tool::sha(&b) != p.sha { return Err(tool::not_it(p.at)); }
        let at = to.join(p.at);
        std::fs::create_dir_all(at.parent().unwrap_or(to))?;
        crate::xxmi::write_atomic(&at, &b)?;
    }
    Ok(())
}

/// The sha256 of the dwmapi.dll gachamod put beside this folder of its own. None: the folder isn't gachamod's.
fn ours(home: &Path) -> Option<String> { serde_json::from_slice::<Value>(&std::fs::read(home.join(OURS)).ok()?).ok()?[ENTRY].as_str().map(str::to_string) }
fn is_ours(entry: &Path, home: &Path) -> bool { ours(home).is_some_and(|s| std::fs::read(entry).is_ok_and(|b| tool::sha(&b) == s)) }

/// Another program in the way: a dwmapi.dll that isn't gachamod's (RE-UE4SS uses that name too), an Anomaly of the player's own, or
/// a mod loader, since two of them in one game is one too many. By name. gachamod's own loader (sigcheck.rs) goes out before it goes in.
pub fn other(game_dir: &Path) -> Option<String> {
    let win = beside_exe(game_dir);
    let (entry, home) = (win.join(ENTRY), win.join(HOME));
    if entry.is_file() && !is_ours(&entry, &home) { return Some(ENTRY.into()); }
    if home.exists() && ours(&home).is_none() { return Some("Anomaly".into()); }
    match super::loader(game_dir) { Some(super::Loader::InGame(n)) => Some(n), _ => None }
}

/// Put it into the game. `chinese`: its window is in Chinese, else in English.
pub(super) fn place(data_dir: &Path, game_dir: &Path, chinese: bool) -> Result<()> {
    if let Some(name) = other(game_dir) {
        return Err(Error::detailed(Error::Invalid(format!("Another mod loader is in the game's folder already ({name}). Take it out with the app that put it there, then try again")), beside_exe(game_dir).display()));
    }
    let (win, from) = (beside_exe(game_dir), kept(data_dir));
    let home = win.join(HOME);
    let parts: Vec<&Part> = for_the_game(chinese).collect();
    if !here(data_dir) { return Err(Error::NotSetUp("Anomaly's files are gone. An antivirus may have taken them".into())); }
    // first where, then what: if gachamod is closed in between, it and the uninstaller still find them
    let mut all = tool::places(&from.join(WHERE))?;
    if !all.contains(&win) { all.push(win.clone()); tool::set_places(&from.join(WHERE), &all)?; }
    let entry = PARTS.iter().find(|p| p.at == ENTRY).map_or("", |p| p.sha);
    let write = |rel: &str, b: &[u8]| -> Result<()> { let at = home.join(rel); std::fs::create_dir_all(at.parent().unwrap_or(&home))?; crate::xxmi::write_atomic(&at, b) };
    if ours(&home).as_deref() != Some(entry) {
        // the one of an older gachamod goes first: the note names one dwmapi.dll
        if win.join(ENTRY).is_file() { std::fs::remove_file(win.join(ENTRY))?; }
        write(OURS, &serde_json::to_vec_pretty(&json!({ ENTRY: entry }))?)?;
    }
    write("anomaly.ini", format!("[Platform]\r\nVisible=0\r\nLanguage={}\r\n\r\n[Telemetry]\r\nEnabled=0\r\n", if chinese { "zh-CN" } else { "en-US" }).as_bytes())?;
    // no plugins from the internet, and none but this one on
    write("plugin-repositories.json", &serde_json::to_vec_pretty(&json!({ "schemaVersion": 1, "enabled": false, "allowInsecureSources": false, "repositories": [] }))?)?;
    write("config/plugin-enablement.json", &serde_json::to_vec_pretty(&json!({ "schemaVersion": 1, "defaultEnabled": false, "plugins": { "anomaly.mod-manager": true } }))?)?;
    write("profiles-local/nte/mods-only.json", &mods_only(&std::fs::read(from.join(PROFILE))?)?)?;
    let answers = home.join("config").join(ANSWERS);
    if let (false, Ok(b)) = (answers.is_file(), std::fs::read(from.join(ANSWERS))) { write(&format!("config/{ANSWERS}"), &b)?; }
    std::fs::create_dir_all(mods_dir(data_dir))?;
    write_settings(&win, &mods_dir(data_dir), &BTreeSet::new(), &BTreeSet::new())?;
    // "Reload world" in its window leaves this behind: with it no mod would switch in the next run without another reload
    let _ = std::fs::remove_file(home.join("state").join("pak-mod-startup.json"));
    for p in parts {
        let to = win.join(p.at);
        let mine = (p.at == PLUGIN).then(|| own(data_dir)).flatten();
        if mine.as_ref().map_or_else(|| is_part(&to, p), |(o, _)| o.is(&to)) { continue; }
        std::fs::create_dir_all(to.parent().unwrap_or(&win))?;
        crate::xxmi::write_atomic(&to, &std::fs::read(mine.map_or_else(|| from.join(p.at), |(_, at)| at))?)?;
    }
    Ok(())
}

/// Anomaly's profile of the game with only `FEATURES` in it, and only the places in the game (symbols) that those name. It looks up every place in
/// there, also one that no feature asks for, such as where the game takes health away.
fn mods_only(profile: &[u8]) -> Result<Vec<u8>> {
    let mut v: Value = serde_json::from_slice(profile)?;
    let needed = |f: &str| FEATURES.contains(&f);
    for k in ["features", "featureLayoutValidators", "featureDependencies"] { if let Some(m) = v[k].as_object_mut() { m.retain(|f, _| needed(f)); } }
    if let Some(l) = v["optionalFeatures"].as_array_mut() { l.retain(|f| f.as_str().is_some_and(needed)); }
    let places: BTreeSet<String> = v["features"].as_object().into_iter().flat_map(|m| m.values()).filter_map(Value::as_array).flatten().filter_map(|s| s.as_str().map(str::to_string)).collect();
    if let Some(m) = v["symbols"].as_object_mut() { m.retain(|s, _| places.contains(s)); }
    // a pattern for a place that isn't in the list makes it stop
    for c in v["layoutCandidates"].as_array_mut().into_iter().flatten() { if let Some(m) = c["symbolPatterns"].as_object_mut() { m.retain(|s, _| places.contains(s)); } }
    Ok(serde_json::to_vec_pretty(&v)?)
}

/// Which sets it loads: everything in gachamod's folder for them, except `off` (file names in small letters), those of mods that are off, and
/// what another library left there. Two that change the same thing both load, as they do without Anomaly: gachamod has its own say about those.
/// `still`: those of mods that are off by now whose turn comes later (`Game::steps`).
pub(super) fn write_settings(win: &Path, mods: &Path, off: &BTreeSet<String>, still: &BTreeSet<String>) -> Result<()> {
    let left = super::read_list(&mods.join(super::LIST));
    let states: serde_json::Map<String, Value> = off.iter().cloned().chain(left.others.keys().chain(&left.off).map(|n| n.to_ascii_lowercase())).filter(|n| !still.contains(n)).map(|n| (n, json!(false))).collect();
    let key = mods.to_string_lossy().replace('\\', "/").to_ascii_lowercase();
    crate::xxmi::write_atomic(&win.join(HOME).join("config").join("pak-mods.json"), &serde_json::to_vec_pretty(&json!({
        "schemaVersion": 1, "enabled": true, "mode": "hot", "forceLoad": true, "modsDirectory": mods.to_string_lossy(), "modStatesByDirectory": { key: states },
    }))?)
}

/// Write down what is on while no game runs. The next run starts with it, whoever starts the game.
pub(super) fn settle(data_dir: &Path, game_dir: &Path) -> Result<()> {
    let win = beside_exe(game_dir);
    if ours(&win.join(HOME)).is_none() { return Ok(()); }
    write_settings(&win, &mods_dir(data_dir), &BTreeSet::new(), &BTreeSet::new())
}

/// It is all there, by size. Without its settings it would load the mods that are off too.
pub(super) fn whole(game_dir: &Path, chinese: bool) -> bool {
    let win = beside_exe(game_dir);
    win.join(HOME).join("config").join("pak-mods.json").is_file() && for_the_game(chinese).all(|p| {
        std::fs::metadata(win.join(p.at)).is_ok_and(|m| m.len() == p.len || (p.at == PLUGIN && OWN.iter().any(|o| m.len() == o.len)))
    })
}

/// Take out what `place` put anywhere, with everything Anomaly wrote beside it. In how many games something is left, held by the
/// running game.
pub(super) fn take_out(data_dir: &Path) -> u32 {
    let from = kept(data_dir);
    let (mut held, mut left) = (0, Vec::new());
    let Ok(all) = tool::places(&from.join(WHERE)) else { return 1 };
    for win in all {
        // its drive may just not be plugged in
        if !win.is_dir() { left.push(win); continue; }
        let (entry, home) = (win.join(ENTRY), win.join(HOME));
        if ours(&home).is_none() { continue; }
        let gone = (!is_ours(&entry, &home) || std::fs::remove_file(&entry).is_ok()) && {
            let _ = std::fs::copy(home.join("config").join(ANSWERS), from.join(ANSWERS));
            // the note last: while anything is left the folder is still gachamod's
            let all_gone = std::fs::read_dir(&home).into_iter().flatten().flatten().filter(|e| e.file_name() != OURS)
                .filter(|e| if e.file_type().is_ok_and(|t| t.is_dir()) { std::fs::remove_dir_all(e.path()) } else { std::fs::remove_file(e.path()) }.is_err()).count() == 0;
            all_gone && std::fs::remove_file(home.join(OURS)).is_ok() && std::fs::remove_dir(&home).is_ok()
        };
        if !gone { held += 1; left.push(win); }
    }
    let _ = tool::set_places(&from.join(WHERE), &left);
    held
}

// ── the running game ──

/// Mods switch in the game that runs now, as far as the last look says.
static LIVE: AtomicBool = AtomicBool::new(false);
pub(super) fn live() -> bool { LIVE.load(Ordering::Relaxed) }

/// The sets a run of the game (its process) didn't take while it ran, as they were then.
static REFUSED: Mutex<BTreeMap<(u32, String), Stamp>> = Mutex::new(BTreeMap::new());

// ── who the player plays ──

/// From the game's world to the name of the kind of thing the player moves, step by step, by the names the profile has for the places.
/// The players are a list, and its first is this one.
const WAY: [Option<&str>; 7] = [Some("world.gameInstance"), Some("gameInstance.localPlayers"), None, Some("localPlayer.controller"), Some("controller.pawn"), Some("object.class"), Some("object.nameOffset")];
fn way(profile: &Value) -> Option<String> {
    WAY.iter().map(|k| k.map_or(Some(0), |k| profile["layout"][k].as_i64())).map(|n| Some(format!(" {}", n?))).collect()
}

/// What the player moves in the running game: "player_036_zankou_C", or a car. Three short questions that only read. `world`: where the
/// way starts, kept for this run of the game.
/// `ask`: None when there was no answer at all, which says nothing about who is played: then this is None too. Some(None): nobody.
pub(super) fn who_moves(ask: &dyn Fn(&str) -> Option<Value>, profile: &dyn Fn() -> Option<Value>, world: &mut Option<String>) -> Option<Option<String>> {
    if world.is_none() {
        let v = ask("ue")?;
        let at = v["symbols"].as_array()?.iter().find(|s| s["id"] == "ue5.GWorld" && s["available"] == json!(true))?["address"].as_str()?.to_string();
        *world = Some(at + &way(&profile()?)?);
    }
    // nobody yet, in a menu or while the game loads
    let way = ask(&format!("chain {}", world.as_ref()?))?;
    let Some(at) = way["address"].as_str() else { return Some(None) };
    let name = ask(&format!("read {at} 4"))?;
    let Some(four) = name["bytes"].as_str().and_then(|b| b.split(' ').map(|b| u32::from_str_radix(b, 16).ok()).collect::<Option<Vec<u32>>>()) else { return Some(None) };
    let id = four.iter().rev().fold(0u32, |n, b| n << 8 | b);
    Some(ask(&format!("ue fname {id}"))?["value"].as_str().map(str::to_string))
}
/// The same in the game `pid`, whose switcher is in `win`.
fn who_moves_in(pid: u32, win: &Path) -> Option<Option<String>> {
    static WORLD: Mutex<(u32, Option<String>)> = Mutex::new((0, None));
    let mut w = WORLD.lock().unwrap_or_else(|e| e.into_inner());
    if w.0 != pid { *w = (pid, None); }
    let ask = |what: &str| tool::ask(&format!(r"\\.\pipe\LOCAL\Anomaly-{pid}"), format!("{what}\n"), Duration::from_millis(1500)).ok();
    who_moves(&ask, &|| serde_json::from_slice(&std::fs::read(win.join(HOME).join("profiles-local").join("nte").join("mods-only.json")).ok()?).ok(), &mut w.1)
}
/// Who is on screen in the game `pid`, whose switcher is in `win`. None: no answer for now.
pub(super) fn who_is_here(pid: u32, win: &Path) -> Option<super::Seen> {
    let moves = who_moves_in(pid, win)?.unwrap_or_default();
    Some(super::Seen { moves, drawn: match drawn_in(pid, Duration::from_millis(500)) { Look::Drawn(who) => Some(who), Look::CantSay => None, Look::Busy => return None } })
}

// ── who the game draws ──

/// What came of asking who is drawn.
#[derive(Debug, PartialEq)]
pub(super) enum Look {
    Drawn(Vec<String>),
    /// It answered a moment ago: a loading screen, or a character is being drawn again.
    Busy,
    /// No such plugin in there, or not any more in this run.
    CantSay,
}
/// The page of memory that gachamod's plugin and gachamod both see, one for each run of the game. Anomaly's pipe takes no questions of a
/// plugin's. The other side of it is `Board` in third-party/anomaly's on_screen.hpp.
#[repr(C)]
pub(super) struct Board {
    pub magic: AtomicU32, pub version: AtomicU32, pub pid: AtomicU32,
    /// 1: it answers. 2: something failed, and it stays quiet until the game closes.
    pub state: AtomicU32,
    /// When gachamod asked last, and when the look at the game began that the names are from. In `now`'s time.
    pub asked: AtomicU64, pub answered: AtomicU64,
    /// Odd while the names are being written.
    pub turn: AtomicU32,
    pub length: AtomicU32, pub names: [AtomicU8; 984],
}
impl Board {
    pub const MAGIC: u32 = 0x4E53_4D47;
    pub fn name(pid: u32) -> String { format!(r"Local\gachamod-nte-screen-{pid}") }
    fn answers(&self, pid: u32) -> bool { [&self.magic, &self.version, &self.pid, &self.state].map(|n| n.load(Ordering::Acquire)) == [Self::MAGIC, 1, pid, 1] }
    /// The last answer: when, and the names. None: it is being written right now.
    fn read(&self) -> Option<(u64, Option<Vec<String>>)> {
        let turn = self.turn.load(Ordering::Acquire);
        let (at, length) = (self.answered.load(Ordering::Relaxed), self.length.load(Ordering::Relaxed) as usize);
        let said: Option<Vec<u8>> = self.names.get(..length).map(|n| n.iter().map(|c| c.load(Ordering::Relaxed)).collect());
        fence(Ordering::Acquire);
        (turn % 2 == 0 && self.turn.load(Ordering::Relaxed) == turn).then(|| (at, said.and_then(|s| names_in(&s))))
    }
    /// `now`: milliseconds since Windows started, the same in every program.
    pub fn ask(&self, pid: u32, now: &dyn Fn() -> u64, patience: Duration) -> Look {
        let (asked, since) = (now(), Instant::now());
        if !self.answers(pid) { return Look::CantSay; }
        self.asked.store(asked, Ordering::Release);
        loop {
            match self.read() { Some((at, said)) if at >= asked => return said.map_or(Look::CantSay, Look::Drawn), _ => {} }
            if !self.answers(pid) { return Look::CantSay; }
            if since.elapsed() >= patience { break; }
            std::thread::sleep(Duration::from_millis(5));
        }
        if now().saturating_sub(self.answered.load(Ordering::Relaxed)) < super::PLAYS_FOR.as_millis() as u64 { Look::Busy } else { Look::CantSay }
    }
}
/// The game's names for characters, a line each: "051_female". None: that isn't what the plugin writes.
fn names_in(said: &[u8]) -> Option<Vec<String>> {
    std::str::from_utf8(said).ok()?.lines().map(|l| {
        let (n, name) = l.split_once('_')?;
        (n.len() == 3 && n.bytes().all(|b| b.is_ascii_digit()) && !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')).then(|| l.to_string())
    }).collect()
}
/// Ask the plugin in the game `pid`.
#[cfg(windows)]
pub(super) fn drawn_in(pid: u32, patience: Duration) -> Look {
    use windows_sys::Win32::{Foundation::CloseHandle, System::Memory::{MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, FILE_MAP_READ, FILE_MAP_WRITE}, System::SystemInformation::GetTickCount64};
    let name: Vec<u16> = Board::name(pid).encode_utf16().chain([0]).collect();
    let h = unsafe { OpenFileMappingW(FILE_MAP_READ | FILE_MAP_WRITE, 0, name.as_ptr()) };
    if h.is_null() { return Look::CantSay; }
    // a page that is smaller than this isn't mapped
    let view = unsafe { MapViewOfFile(h, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, std::mem::size_of::<Board>()) };
    unsafe { CloseHandle(h) };
    if view.Value.is_null() { return Look::CantSay; }
    let said = unsafe { &*view.Value.cast::<Board>() }.ask(pid, &|| unsafe { GetTickCount64() }, patience);
    unsafe { UnmapViewOfFile(view) };
    said
}
#[cfg(not(windows))]
pub(super) fn drawn_in(_: u32, _: Duration) -> Look { Look::CantSay }
/// The number and the name in a character's class: ("036", "zankou"). None for a car and everything else.
pub(super) fn character_in(class: &str) -> Option<(&str, &str)> {
    let rest = class.get(..7).filter(|p| p.eq_ignore_ascii_case("player_")).map(|_| &class[7..])?;
    let (n, name) = rest.split_once('_').unwrap_or((rest, ""));
    (!n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).then(|| (n, name.trim_end_matches("_C")))
}

type Ask = Box<dyn Fn(&str) -> std::result::Result<Value, String>>;
/// Anomaly in the running game, ready to switch mods.
pub(crate) struct Game { ask: Ask, patience: Duration, between: Duration, own: bool, pid: u32, win: PathBuf, mods: PathBuf, off: RefCell<BTreeSet<String>>, new: RefCell<Vec<PathBuf>>, gone: RefCell<Vec<PathBuf>> }

/// Find it in one of these processes (the game's).
pub(super) fn connect(pids: &[u32], data_dir: &Path, game_dir: &Path, patience: Duration) -> std::result::Result<Game, Away> {
    let mut found = Err(Away::NotThere);
    for &pid in pids {
        let ask = move |what: &str, wait| tool::ask(&format!(r"\\.\pipe\LOCAL\Anomaly-{pid}"), format!("{what}\n"), wait);
        // `available`: it has found where the game keeps its mods
        match tool::greet(patience, &|wait| ask("pak status", wait), &|v| (v["mode"] == "hot").then(|| v["available"] == json!(true))) {
            Ok(_) => { found = Ok(Game::new(Box::new(move |what| ask(what, Duration::from_secs(60))), Duration::from_secs(20), pid, beside_exe(game_dir), mods_dir(data_dir))); break; }
            Err(Away::Busy) => found = Err(Away::Busy),
            Err(Away::NotThere) => {}
        }
    }
    // busy isn't gone
    if !matches!(found, Err(Away::Busy)) { LIVE.store(found.is_ok(), Ordering::Relaxed); }
    if let Ok(g) = &found { DRAWS_ALL.store(g.own, Ordering::Relaxed); }
    found
}

fn key(pak: &Path) -> String { pak.file_name().unwrap_or_default().to_string_lossy().to_ascii_lowercase() }
fn slashes(p: &str) -> String { p.replace('\\', "/").to_lowercase() }
fn sets(v: &Value) -> impl Iterator<Item = &Value> { v["mods"].as_array().into_iter().flatten() }
fn is_in(v: &Value, pak: &Path) -> bool { sets(v).any(|m| m["state"] == "mounted" && m["file"].as_str().is_some_and(|f| slashes(f) == slashes(&pak.to_string_lossy()))) }
fn trouble(v: &Value) -> Kept { if v["fullFidelity"] == json!(true) { Kept::World } else { v["lastError"].as_str().unwrap_or("refused").into() } }

/// The characters a set dresses, by the game's numbers for them: ".../Player/051_female/..." is 051.
fn dresses(pak: &Path) -> BTreeSet<String> {
    let toc = pak.with_extension("utoc");
    let Some((at, m)) = [toc.as_path(), pak].into_iter().find_map(|f| Some((f, std::fs::metadata(f).ok()?))) else { return BTreeSet::new() };
    let Ok(time) = m.modified() else { return BTreeSet::new() };
    super::contents(at, m.len(), time).files.iter().flat_map(|f| f.split('/')).filter_map(|p| p.split_once('_')).map(|(n, _)| n).filter(|n| n.len() == 3 && n.bytes().all(|b| b.is_ascii_digit())).map(str::to_string).collect()
}
/// At most this many looks for one change, 1.5 s apart: the rest goes with the last.
const STEPS: usize = 6;
/// What has to wait at each look but the last: the sets that aren't to come in yet, and those that aren't to go yet. The plugin draws all
/// that changed since its last look, or nothing of it when it can't draw one (Zero (F) out of her own look), so each character goes alone.
/// Sets without a character come in with the first look, since another may need their materials, and go with the last.
fn steps(new: &[PathBuf], gone: &[PathBuf]) -> Vec<(BTreeSet<String>, BTreeSet<String>)> {
    let mut groups: Vec<(BTreeSet<String>, Vec<String>)> = Vec::new();
    for p in new.iter().chain(gone) {
        let (mut who, mut names) = (dresses(p), vec![key(p)]);
        if who.is_empty() { continue; }
        // a set for two characters makes them one
        for (w, n) in groups.extract_if(.., |(w, _)| !w.is_disjoint(&who)).collect::<Vec<_>>() { who.extend(w); names.extend(n); }
        groups.push((who, names));
    }
    (1..groups.len().min(STEPS)).map(|n| {
        let wait: BTreeSet<&String> = groups[n..].iter().flat_map(|(_, names)| names).collect();
        let those = |l: &[PathBuf], all: bool| l.iter().filter(|p| wait.contains(&key(p)) || (all && dresses(p).is_empty())).map(|p| key(p)).collect();
        (those(new, false), those(gone, true))
    }).collect()
}

impl Game {
    /// `patience`: how long a set may fail before that counts. The game may still be starting.
    pub(super) fn new(ask: Ask, patience: Duration, pid: u32, win: PathBuf, mods: PathBuf) -> Game {
        // what stays out was written down, also by the gachamod that ran before this one
        let set: Value = std::fs::read(win.join(HOME).join("config").join("pak-mods.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let off = set["modStatesByDirectory"].as_object().into_iter().flat_map(|d| d.values()).filter_map(Value::as_object).flatten().filter(|(_, on)| **on == json!(false)).map(|(n, _)| n.clone()).collect();
        // the plugin looks once a second
        let between = if patience.is_zero() { patience } else { Duration::from_millis(1500) };
        let own = OWN.iter().any(|o| o.is(&win.join(PLUGIN)));
        Game { ask, patience, between, own, pid, win, mods, off: RefCell::new(off), new: RefCell::default(), gone: RefCell::default() }
    }
    fn pak(&self, what: &str) -> std::result::Result<Value, Kept> {
        let v = (self.ask)(&format!("pak {what}"))?;
        if v["ok"] == json!(false) { Err(v["error"].as_str().unwrap_or("refused").into()) } else { Ok(v) }
    }
    /// Write down what stays out and have it follow now. How things are then.
    fn follow(&self) -> std::result::Result<Value, Kept> { self.follow_but(&BTreeSet::new(), &BTreeSet::new()) }
    /// `later`: what isn't to come in yet. `still`: what isn't to go yet.
    fn follow_but(&self, later: &BTreeSet<String>, still: &BTreeSet<String>) -> std::result::Result<Value, Kept> {
        let off = self.off.borrow().iter().filter(|n| !still.contains(*n)).chain(later).cloned().collect();
        write_settings(&self.win, &self.mods, &off, still).map_err(|e| e.to_string())?;
        self.pak("reload")
    }
    /// It can load mods in this version of the game, whether or not it takes all of these.
    pub(super) fn works(&self) -> bool { self.pak("status").is_ok_and(|v| !v["lastError"].is_string() || v["worldReloadPending"] == json!(true) || sets(&v).next().is_some()) }
}

impl Swap for Game {
    fn version(&self) -> String { VERSION.into() }
    fn wont(&self, pak: &Path) -> Option<bool> { Some(REFUSED.lock().unwrap_or_else(|e| e.into_inner()).contains_key(&(self.pid, key(pak)))) }
    fn mounted(&self) -> std::result::Result<Vec<String>, Kept> {
        Ok(sets(&self.pak("status")?).filter(|m| m["state"] == "mounted").filter_map(|m| m["file"].as_str()).map(slashes).collect())
    }
    /// Loaded with the others (`show`): each look of Anomaly's goes over all of them.
    fn add(&self, pak: &Path) -> std::result::Result<(), Kept> {
        let (key, now) = (key(pak), std::fs::metadata(pak).ok().map(|m| stamp(&m)));
        // it refused this very file in this run of the game already, and said so
        if REFUSED.lock().unwrap_or_else(|e| e.into_inner()).get(&(self.pid, key.clone())).is_some_and(|was| Some(was) == now.as_ref()) { return Ok(()); }
        self.off.borrow_mut().remove(&key);
        self.new.borrow_mut().push(pak.to_path_buf());
        Ok(())
    }
    fn drop(&self, pak: &Path) -> std::result::Result<(), Kept> {
        self.off.borrow_mut().insert(key(pak));
        let v = self.follow()?;
        if is_in(&v, pak) { Err(trouble(&v)) } else { Ok(()) }
    }
    /// Gone with the next look (`show`), together with what comes in its place: the plugin draws the character again after each look.
    fn rest(&self, pak: &Path) -> std::result::Result<(), Kept> {
        self.off.borrow_mut().insert(key(pak));
        self.gone.borrow_mut().push(pak.to_path_buf());
        Ok(())
    }
    fn show(&self) -> std::result::Result<(), Kept> {
        let (new, gone) = (self.new.take(), self.gone.take());
        // gachamod's plugin draws all in one look, and tries each character by itself only when that didn't work
        let steps = if self.own { Vec::new() } else { steps(&new, &gone) };
        let (mb, begun, drawn) = (self.unread(&new), Instant::now(), self.own.then(|| Drawn::from_now(&self.win)));
        super::under_way("nte", Some(takes(mb) + (self.between + LOOK) * steps.len() as u32));
        self.bring(&new, &gone, steps)?;
        READ.lock().unwrap_or_else(|e| e.into_inner()).extend(new.iter().map(|p| (self.pid, key(p))));
        let Some(drawn) = drawn else { return Ok(()) };
        let went = drawn.wait(if self.patience.is_zero() { self.patience } else { Duration::from_secs(6) });
        if went.is_some() { took(mb, begun.elapsed()); }
        if went == Some(false) { Err(Kept::Undrawn) } else { Ok(()) }
    }
}

impl Game {
    /// How much of these sets this run of the game hasn't read yet, in MB.
    fn unread(&self, new: &[PathBuf]) -> f64 {
        let read = READ.lock().unwrap_or_else(|e| e.into_inner());
        let size = |p: &PathBuf| ["pak", "utoc", "ucas"].iter().filter_map(|e| std::fs::metadata(p.with_extension(e)).ok()).map(|m| m.len()).sum::<u64>();
        new.iter().filter(|p| !read.contains(&(self.pid, key(p)))).map(size).sum::<u64>() as f64 / 1_048_576.0
    }
    /// Have the game load and drop them.
    fn bring(&self, new: &[PathBuf], gone: &[PathBuf], steps: Vec<(BTreeSet<String>, BTreeSet<String>)>) -> std::result::Result<(), Kept> {
        // one character after the other. The last ones go with the look below, which is over all of them
        for (later, still) in steps {
            if let Err(e) = self.follow_but(&later, &still) {
                // never left halfway: it looks at the file by itself too, and the next change only names what is different then
                write_settings(&self.win, &self.mods, &self.off.borrow(), &BTreeSet::new()).map_err(|e| e.to_string())?;
                return Err(e);
            }
            std::thread::sleep(self.between);
        }
        let missing = |v: &Value| new.iter().filter(|p| !is_in(v, p)).cloned().collect::<Vec<_>>();
        let mut now = self.follow()?;
        if gone.iter().any(|p| is_in(&now, p)) { return Err(trouble(&now)); }
        let mut out = missing(&now);
        if out.is_empty() { return Ok(()); }
        // the player reloaded the world in its window: from then on every change waits for the next time they do
        if now["fullFidelity"] == json!(true) { return Err(Kept::World); }
        if now["worldReloadPending"] == json!(true) {
            // one that changes the game's own scripts holds up all the others that are new, so they go in one by one
            self.off.borrow_mut().extend(out.iter().map(|p| key(p)));
            self.follow()?;
            for p in &out {
                self.off.borrow_mut().remove(&key(p));
                if self.follow()?["worldReloadPending"] == json!(true) { self.off.borrow_mut().insert(key(p)); }
            }
            now = self.follow()?;
        }
        let since = Instant::now();
        while since.elapsed() < self.patience && sets(&now).any(|m| m["state"] == "failed" && m["nativeFault"] != json!(true)) {
            std::thread::sleep(Duration::from_millis(700));
            now = self.pak("status")?;
        }
        out = missing(&now);
        if out.is_empty() { return Ok(()); }
        // nothing goes in at all
        if now["lastError"].is_string() && !sets(&now).any(|m| m["state"] == "failed") { return Err(trouble(&now)); }
        // the others work without them, and it needn't try again at every change
        self.off.borrow_mut().extend(out.iter().map(|p| key(p)));
        self.follow()?;
        REFUSED.lock().unwrap_or_else(|e| e.into_inner()).extend(out.iter().filter_map(|p| Some(((self.pid, key(p)), stamp(&std::fs::metadata(p).ok()?)))));
        for m in sets(&now).filter(|m| m["state"] == "failed") { crate::logs::info(format!("Anomaly didn't load {}: {}", m["id"], m["message"])); }
        Err(Kept::AtStart(out.iter().map(|p| p.file_stem().unwrap_or_default().to_string_lossy().into_owned()).collect()))
    }
}
