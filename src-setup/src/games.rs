//! The games a fresh install asks about, which of them are on this PC, and the note that hands the picks to gachamod.
//!
//! Finding them is a short version of the app's own search (crates/gacha-core/src/games.rs `discover`): the folders
//! XXMI Launcher, HoYoPlay, Kuro's and GRYPHLINK's launchers and Windows' list of programs this account ran name,
//! each checked for the game's exe. Setup doesn't link gacha-core, which would make the download several MB bigger.
use serde::Serialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

struct Pick { id: &'static str, exes: &'static [&'static str], folders: &'static [&'static str] }

/// The main games, in the app's order. Petit Planet joins once curated/games.json lists it.
const PICKS: &[Pick] = &[
    Pick { id: "gi", exes: &["GenshinImpact.exe", "YuanShen.exe"], folders: &["Genshin Impact Game"] },
    Pick { id: "hsr", exes: &["StarRail.exe"], folders: &["Star Rail Games"] },
    Pick { id: "zzz", exes: &["ZenlessZoneZero.exe", "ZenlessZoneZeroBeta.exe"], folders: &["ZenlessZoneZero Game"] },
    Pick { id: "ww", exes: &["Wuthering Waves.exe"], folders: &["Wuthering Waves Game"] },
    Pick { id: "hi3", exes: &["BH3.exe"], folders: &["Honkai Impact 3rd game"] },
    Pick { id: "ef", exes: &["Endfield.exe"], folders: &["EndField Game"] },
    Pick { id: "nte", exes: &["NTEGlobalLauncher.exe", "NTELauncher.exe", "NTETWLauncher.exe"], folders: &["Neverness To Everness", "NTE", "異環"] },
    Pick { id: "sp", exes: &["SilverPalaceClient.exe", r"SilverPalace\Binaries\Win64\SilverPalaceClient-Win64-Shipping.exe"], folders: &["Silver Palace", "Silver Palace Epic", "Silver Palace BiliBili", r"epic\Game\Silver Palace Epic"] },
];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice { id: &'static str, name: &'static str, short: &'static str, accent: &'static str }

/// The games the install card offers.
pub fn choices() -> Vec<Choice> {
    PICKS.iter().filter_map(|p| crate::look::game_names(p.id).map(|(name, short, accent)| Choice { id: p.id, name, short, accent })).collect()
}

/// `ids` that are games the card offers, in the app's order, once each.
pub fn in_order(ids: &[String]) -> Vec<String> {
    PICKS.iter().filter(|p| ids.iter().any(|i| i == p.id)).map(|p| p.id.to_string()).collect()
}

/// The note setup leaves for gachamod's first start (src-tauri commands::system::setup_games).
const NOTE: &str = "setup-game.json";

/// After a fresh install: the games picked on the card, `{"games":["zzz","gi"]}`.
pub fn leave_note(games: &[String]) {
    let dir = crate::sys::roaming_appdata().join(crate::sys::IDENTIFIER);
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join(NOTE), json!({ "games": games }).to_string());
}

/// The games the card offers that are on this PC.
pub fn found() -> Vec<&'static str> {
    let places = places();
    PICKS.iter().filter(|p| places.iter().any(|d| has_game(p, d))).map(|p| p.id).collect()
}

/// The game's exe in `dir`, or in its usual folder inside `dir`.
fn has_game(p: &Pick, dir: &Path) -> bool {
    p.exes.iter().any(|e| dir.join(e).is_file() || p.folders.iter().any(|f| dir.join(f).join(e).is_file()))
}

/// Folders that may hold a game, or hold a game's usual folder.
fn places() -> Vec<PathBuf> {
    let appdata = crate::sys::roaming_appdata();
    let mut out: Vec<PathBuf> = [r"C:\Program Files\HoYoPlay\games", r"C:\Program Files\miHoYo Launcher\games", r"C:\Program Files\Wuthering Waves",
        r"C:\Wuthering Waves", r"D:\Wuthering Waves", r"C:\Program Files\GRYPHLINK\games", r"D:\GRYPHLINK\games",
        r"C:\Program Files\SilverPalaceLauncherGlobal", r"C:\SilverPalaceLauncherGlobal", r"D:\SilverPalaceLauncherGlobal", r"D:\Games\SilverPalaceLauncherGlobal",
        r"C:\Program Files\Epic Games\SilverPalaceLauncherEpic",
        r"C:\Program Files", r"C:\Program Files (x86)", r"C:\Games", r"D:\", r"D:\Games", r"D:\Program Files", r"C:\Program Files\Epic Games", r"C:\Program Files (x86)\Steam\steamapps\common"].into_iter().map(PathBuf::from).collect();
    // XXMI Launcher's game folders
    if let Some(cfg) = std::fs::read_to_string(appdata.join("XXMI Launcher").join("XXMI Launcher Config.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
        if let Some(map) = cfg["Importers"].as_object() {
            out.extend(map.values().filter_map(|i| i["Importer"]["game_folder"].as_str()).filter(|s| !s.trim().is_empty()).map(PathBuf::from));
        }
    }
    // HoYoPlay (Cognosphere) and the CN launcher (miHoYo) list their games in gamedata.dat
    for base in [appdata.join("Cognosphere").join("HYP"), appdata.join("miHoYo").join("HYP")] {
        for f in files_named(&base, "gamedata.dat", 4) { out.extend(std::fs::read(f).map(|d| hoyoplay_paths(&d)).unwrap_or_default()); }
    }
    // Kuro's launcher (Wuthering Waves)
    for f in files_named(&appdata.join("KRLauncher"), "kr_starter_game.json", 5) {
        let path = std::fs::read_to_string(f).ok().and_then(|t| serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).ok())
            .and_then(|v| v["path"].as_str().map(PathBuf::from));
        out.extend(path);
    }
    out.extend(registry_places());
    out
}

/// Files called `name` under `dir`, up to `depth` folders down.
fn files_named(dir: &Path, name: &str, depth: u32) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
    let mut out = Vec::new();
    for e in rd.flatten() {
        let p = e.path();
        if e.file_type().is_ok_and(|t| t.is_dir()) { if depth > 0 { out.extend(files_named(&p, name, depth - 1)); } }
        else if e.file_name().to_string_lossy().eq_ignore_ascii_case(name) { out.push(p); }
    }
    out
}

/// `"installPath":"..."` and `"persistentInstallPath":"..."` in HoYoPlay's gamedata.dat (binary, with JSON inside).
fn hoyoplay_paths(data: &[u8]) -> Vec<PathBuf> {
    let text = String::from_utf8_lossy(data);
    let mut out = Vec::new();
    for key in ["\"installPath\":\"", "\"persistentInstallPath\":\""] {
        for part in text.split(key).skip(1) {
            let b = part.as_bytes();
            let mut end = 0;
            while end < b.len() && b[end] != b'"' { end += if b[end] == b'\\' { 2 } else { 1 }; }
            if let Ok(s) = serde_json::from_str::<String>(&format!("\"{}\"", &part[..end.min(part.len())])) {
                if !s.is_empty() { out.push(PathBuf::from(s)); }
            }
        }
    }
    out
}

/// GRYPHLINK's install folders, and the folders of programs this Windows account ran (MuiCache and the taskbar's
/// FeatureUsage keys name them by full path).
fn registry_places() -> Vec<PathBuf> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};
    use winreg::RegKey;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let mut out = Vec::new();
    if let Ok(k) = hkcu.open_subkey_with_flags(r"Software\GRYPHLINK\Launcher", KEY_READ) {
        for sub in k.enum_keys().flatten() {
            if let Ok(p) = k.open_subkey(&sub).and_then(|s| s.get_value::<String, _>("install_path")) { out.push(PathBuf::from(p).join("games")); }
        }
    }
    // Silver Palace's launcher, as Windows lists it under Installed apps
    for key in ["SilverPalaceLauncherGlobal", "SilverPalaceLauncherCN", "SilverPalaceLauncherBilibili"] {
        for (root, at) in [(HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"), (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
            (HKEY_CURRENT_USER, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall")] {
            if let Ok(p) = RegKey::predef(root).open_subkey_with_flags(format!(r"{at}\{key}"), KEY_READ).and_then(|k| k.get_value::<String, _>("InstallLocation")) {
                out.push(PathBuf::from(p.trim().trim_matches('"')));
            }
        }
    }
    let exes: Vec<String> = PICKS.iter().flat_map(|p| p.exes.iter().map(|e| format!("\\{}", e.to_ascii_lowercase()))).collect();
    for key in [
        r"Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\MuiCache",
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\FeatureUsage\AppSwitched",
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\FeatureUsage\ShowJumpView",
    ] {
        let Ok(k) = hkcu.open_subkey_with_flags(key, KEY_READ) else { continue };
        for (name, _) in k.enum_values().flatten() {
            let lower = name.to_ascii_lowercase();
            // "D:\Games\Genshin Impact Game\GenshinImpact.exe.FriendlyAppName": the folder before a game's exe name
            if let Some(i) = exes.iter().find_map(|e| lower.find(e.as_str()).filter(|i| matches!(lower.as_bytes().get(i + e.len()), None | Some(b'.')))) {
                out.push(PathBuf::from(&name[..i]));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_keep_the_app_order() {
        assert_eq!(in_order(&["ef".into(), "zzz".into(), "nope".into(), "zzz".into()]), vec!["zzz".to_string(), "ef".to_string()]);
        assert_eq!(choices().len(), PICKS.len());
    }

    #[test]
    fn reads_hoyoplay_paths() {
        let data = b"\x00\x01{\"installPath\":\"D:\\\\Games\\\\Star Rail Games\",\"x\":1}\x02\"persistentInstallPath\":\"\"";
        assert_eq!(hoyoplay_paths(data), vec![PathBuf::from(r"D:\Games\Star Rail Games")]);
    }
}
