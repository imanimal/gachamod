//! ReShade (filters over the picture) and OptiScaler (DLSS, FSR, XeSS) for the games, so nobody needs a second launcher for them. Both come from
//! their makers' own addresses when the player turns them on, at a version that was read and checked here (sha256). Settings, presets, and effects
//! live in gachamod's data folder (`graphics`), so a launcher that cleans the game's folder or a game update never takes them.
//!
//! Two ways in. An Unreal game takes them as `dxgi.dll` beside its exe (`ingame_files.rs` keeps the list of what is there). A game that starts
//! through XXMI gets ReShade from XXMI's "Inject Libraries" list. XXMI signs that list, so only the player can add to it, in XXMI: gachamod
//! readies the file, says what to add, and sees when it's there. Owner: LIBRARY area.
use crate::error::{Error, Result};
use crate::ingame_files::{self as files, File, Keeper};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};

const RESHADE_VERSION: &str = "6.9.1";
/// The build without add-ons: the signed one, made for online games too.
const RESHADE_URL: &str = "https://reshade.me/downloads/ReShade_Setup_6.9.1.exe";
const RESHADE_SHA: &str = "383354d97bab8378bcc132e2e214010f7220f45021903108754bc4dac01b8eca";
const RESHADE_DLL_SHA: &str = "6a8c5eef0e68edc7cbc97d5bb215a765345bf02d945d2fd16d7807f77cc4a5a5";
const OPTI_VERSION: &str = "0.9.5";
const OPTI_URL: &str = "https://github.com/optiscaler/OptiScaler/releases/download/v0.9.5/Optiscaler_0.9.5-final.20261116.7z";
const OPTI_SHA: &str = "77e3ed76bed04e1fb32bacb5a72799ff172f3da22ed5231c0cf3e84fe6761662";
/// What a DirectX 12 game needs of it (the rest is for Vulkan and other setups).
const OPTI_FILES: &[(&str, &str)] = &[
    ("OptiScaler.dll", "e2300905b2b7e6e14c8c4b02c0c555c4582fafc92a2e36e117ce027b7e259d59"),
    ("OptiScaler.ini", "4f3314dc1fc4ecad800b2ce99c2adf972eda3954504dc3a273487ddaab75924d"),
    ("amd_fidelityfx_dx12.dll", "e2191d3c0828be45eb8affd4e3ec0378f2293adc345b772a7170edcf3b021ecb"),
    ("amd_fidelityfx_upscaler_dx12.dll", "aad4fccccb29084a655f9a4f9f613bd22c8c03fb4a0f8840148cc6543b4ccace"),
    ("amd_fidelityfx_framegeneration_dx12.dll", "e6843252f58b0341a0d80f6a20bc0d840643ee95bc48c22cac08745344577bb6"),
    ("libxess.dll", "251659dd84a3e84de67c886a4186e01f3eca49b00641906fe38bb6b807e5d5b7"),
    ("libxell.dll", "d2030dcd694fda8f2ec7e044b13e6db8f0b56d4ba9113a5efad334e3f3ded8c7"),
    ("libxess_fg.dll", "ec5e0c65e075570c6ede72618bb666d0be0c2e10b2ea9762c0fe8cb8e375ab27"),
    ("D3D12_Optiscaler/D3D12Core.dll", "07d286c306f8117321422affd9e6388c12d0fb4be1c7fc689d9e899324feeb24"),
];
/// The list ReShade's own installer offers.
const PACKS_URL: &str = "https://raw.githubusercontent.com/crosire/reshade-shaders/list/EffectPackages.ini";
/// ReShade takes a file whose name starts like this for the game's own Direct3D, so its settings lie beside it (reshade dll_main.cpp).
const XXMI_FILE: &str = "d3d11_reshade.dll";

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Way { Folder, Xxmi }
/// How ReShade gets into a game. None: gachamod has no way for it.
pub fn way(game: &str) -> Option<Way> {
    // on Linux, Wine would have to be told to load the file, which nobody here could try
    if !cfg!(windows) { return None; }
    match crate::games::def(game)? { g if g.paks() => Some(Way::Folder), g if g.xxmi => Some(Way::Xxmi), _ => None }
}
/// OptiScaler needs a DirectX 12 game with an upscaler of its own.
pub fn scales(game: &str) -> bool { way(game) == Some(Way::Folder) }

fn root(data: &Path) -> PathBuf { data.join("graphics") }
/// A game's own part: ReShade.ini, presets, OptiScaler.ini.
pub fn home(data: &Path, game: &str) -> PathBuf { root(data).join(game) }
fn reshade_dll(data: &Path) -> PathBuf { root(data).join("reshade").join("ReShade64.dll") }
fn opti_dir(data: &Path) -> PathBuf { root(data).join("optiscaler") }
pub(crate) fn effects(data: &Path) -> PathBuf { root(data).join("effects") }
fn owner(game: &str) -> String { format!("{game}.graphics") }
fn on(db: &crate::db::Db, key: String) -> bool { db.setting(&key).ok().flatten().as_deref() == Some("1") }
pub fn reshade_on(db: &crate::db::Db, game: &str) -> bool { way(game).is_some() && on(db, format!("{game}.reshade")) }
pub fn opti_on(db: &crate::db::Db, game: &str) -> bool { scales(game) && on(db, format!("{game}.optiscaler")) }

async fn load(http: &reqwest::Client, url: &str, most: u64, progress: &(impl Fn(u64, u64) + Send + Sync)) -> Result<Vec<u8>> {
    let mut answer = http.get(url).send().await?.error_for_status()?;
    let (all, mut b) = (answer.content_length().unwrap_or(0), Vec::new());
    while let Some(part) = answer.chunk().await? {
        b.extend_from_slice(&part);
        if b.len() as u64 > most { return Err(Error::Invalid("The download is larger than it should be, so it wasn't used".into())); }
        progress(b.len() as u64, all);
    }
    Ok(b)
}
fn check(b: &[u8], sha: &str, name: &str) -> Result<()> {
    if hex::encode(Sha256::digest(b)) == sha { Ok(()) } else { Err(Error::Invalid(format!("{name} isn't the file gachamod checked, so it wasn't used"))) }
}

fn is(path: &Path, sha: &str) -> bool { files::sha(path).as_deref() == Some(sha) }

/// Load ReShade if the checked file isn't here (anymore). Its setup is an archive with the file in it; the setup itself never runs.
pub async fn get_reshade(http: &reqwest::Client, data: &Path, progress: impl Fn(u64, u64) + Send + Sync) -> Result<()> {
    let dll = reshade_dll(data);
    if is(&dll, RESHADE_DLL_SHA) { return Ok(()); }
    let b = load(http, RESHADE_URL, 40_000_000, &progress).await?;
    check(&b, RESHADE_SHA, "ReShade")?;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(b)).map_err(|e| Error::Archive(e.to_string()))?;
    let mut out = Vec::new();
    z.by_name("ReShade64.dll").map_err(|e| Error::Archive(e.to_string()))?.read_to_end(&mut out)?;
    check(&out, RESHADE_DLL_SHA, "ReShade")?;
    std::fs::create_dir_all(root(data).join("reshade"))?;
    crate::xxmi::write_atomic(&dll, &out)
}

/// Load OptiScaler if one of the checked files isn't here (70 MB).
pub async fn get_opti(http: &reqwest::Client, data: &Path, progress: impl Fn(u64, u64) + Send + Sync) -> Result<()> {
    let dir = opti_dir(data);
    if OPTI_FILES.iter().all(|(f, sha)| is(&dir.join(f), sha)) { return Ok(()); }
    let b = load(http, OPTI_URL, 200_000_000, &progress).await?;
    check(&b, OPTI_SHA, "OptiScaler")?;
    let tmp = root(data).join("optiscaler-tmp");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp)?;
    let packed = tmp.join("o.7z");
    std::fs::write(&packed, b)?;
    crate::archive::extract(&packed, &tmp.join("x"))?;
    for (f, _) in OPTI_FILES {
        let to = dir.join(f);
        std::fs::create_dir_all(to.parent().unwrap_or(&dir))?;
        let _ = std::fs::remove_file(&to);
        std::fs::rename(tmp.join("x").join(f), &to)?;
    }
    let _ = std::fs::remove_dir_all(&tmp);
    if OPTI_FILES.iter().all(|(f, sha)| is(&dir.join(f), sha)) { Ok(()) } else { Err(Error::Invalid("OptiScaler isn't the file gachamod checked, so it wasn't used".into())) }
}

// ── effects ──

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pack { pub id: String, pub name: String, pub about: String, pub page: String, pub effects: usize, pub standard: bool, pub have: bool, #[serde(skip)] pub url: String, /** Files its installer leaves out. */ #[serde(skip)] pub deny: Vec<String> }

/// ReShade's list, as its installer has it. Only packs from GitHub.
fn parse_packs(text: &str) -> Vec<Pack> {
    let mut out: Vec<Pack> = Vec::new();
    for line in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
        if line.starts_with('[') { out.push(Pack { id: String::new(), name: String::new(), about: String::new(), page: String::new(), effects: 0, standard: false, have: false, url: String::new(), deny: Vec::new() }); continue; }
        let (Some(p), Some((k, v))) = (out.last_mut(), line.split_once('=')) else { continue };
        match k {
            "PackageName" => p.name = v.into(),
            "PackageDescription" => p.about = v.into(),
            "DownloadUrl" => { p.url = v.into(); p.id = v.trim_start_matches("https://github.com/").split("/archive").next().unwrap_or_default().to_lowercase().replace('/', "~") + if v.contains("legacy") { "~legacy" } else { "" }; }
            "RepositoryUrl" => p.page = v.into(),
            "EffectFiles" => p.effects = v.split(',').filter(|s| !s.trim().is_empty()).count(),
            "DenyEffectFiles" => p.deny = v.split(',').map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()).collect(),
            "Enabled" => p.standard = v == "1",
            _ => {}
        }
    }
    out.retain(|p| p.url.starts_with("https://github.com/") && p.url.ends_with(".zip") && !p.name.is_empty() && p.id.chars().all(|c| c.is_ascii_alphanumeric() || "~-_.".contains(c)) && !p.id.contains(".."));
    out
}

/// The packs there are, from the list kept here (a day old at most) or a new one.
pub async fn packs(http: &reqwest::Client, data: &Path) -> Result<Vec<Pack>> {
    let kept = root(data).join("packs.ini");
    let fresh = std::fs::metadata(&kept).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e.as_secs() < 86_400));
    if !fresh {
        match load(http, PACKS_URL, 2_000_000, &|_, _| {}).await {
            Ok(b) if !parse_packs(&String::from_utf8_lossy(&b)).is_empty() => { std::fs::create_dir_all(root(data))?; crate::xxmi::write_atomic(&kept, &b)?; }
            Err(e) if !kept.is_file() => return Err(e),
            _ => {}
        }
    }
    let mut out = parse_packs(&std::fs::read_to_string(&kept).unwrap_or_default());
    for p in &mut out { p.have = effects(data).join(&p.id).is_dir(); }
    Ok(out)
}

/// Load a pack's effects and pictures, nothing else of what is in its archive.
pub async fn get_pack(http: &reqwest::Client, data: &Path, id: &str, progress: impl Fn(u64, u64) + Send + Sync) -> Result<()> {
    let p = packs(http, data).await?.into_iter().find(|p| p.id == id).ok_or_else(|| Error::Invalid("ReShade's list doesn't have these effects anymore".into()))?;
    if p.have { return Ok(()); }
    let b = load(http, &p.url, 400_000_000, &progress).await?;
    unpack(b, &effects(data).join(&p.id), &p.deny)
}
/// The packs its installer ticks, the first time ReShade is turned on: without any, its window in the game is empty. ReShade works
/// without them too, so what doesn't load is for the next time.
pub async fn first_packs(http: &reqwest::Client, data: &Path) {
    let mark = root(data).join("first-packs");
    if mark.is_file() { return; }
    let Ok(all) = packs(http, data).await else { return };
    for p in all.iter().filter(|p| p.standard) {
        if let Err(e) = get_pack(http, data, &p.id, |_, _| {}).await { crate::logs::warn(format!("ReShade's {}: {e}", p.name)); return; }
    }
    let _ = std::fs::write(mark, "");
}
fn unpack(zip: Vec<u8>, to: &Path, deny: &[String]) -> Result<()> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(zip)).map_err(|e| Error::Archive(e.to_string()))?;
    let tmp = to.with_extension("tmp");
    let _ = std::fs::remove_dir_all(&tmp);
    let mut n = 0;
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| Error::Archive(e.to_string()))?;
        let Some(rel) = f.enclosed_name().map(|p| p.components().skip(1).collect::<PathBuf>()).filter(|p| !p.as_os_str().is_empty()) else { continue };
        let ext = rel.extension().unwrap_or_default().to_string_lossy().to_lowercase();
        if deny.contains(&rel.file_name().unwrap_or_default().to_string_lossy().to_lowercase()) { continue; }
        if f.is_dir() || !["fx", "fxh", "png", "jpg", "jpeg", "bmp", "tga", "dds", "cube"].contains(&ext.as_str()) || f.size() > 200_000_000 { continue; }
        let at = tmp.join(rel);
        std::fs::create_dir_all(at.parent().unwrap_or(&tmp))?;
        std::io::copy(&mut f, &mut std::fs::File::create(at)?)?;
        n += u32::from(ext == "fx");
    }
    if n == 0 { let _ = std::fs::remove_dir_all(&tmp); return Err(Error::Invalid("There are no effects in this download".into())); }
    let _ = std::fs::remove_dir_all(to);
    std::fs::rename(&tmp, to)?;
    Ok(())
}
/// Take a pack's effects out again: files gachamod loaded, which it can load again.
pub fn drop_pack(data: &Path, id: &str) -> Result<()> {
    if id.is_empty() || id.contains(['/', '\\', ':']) || id.contains("..") { return Err(Error::Invalid("There's no such pack".into())); }
    let at = effects(data).join(id);
    if at.is_dir() { std::fs::remove_dir_all(at)?; }
    Ok(())
}

// ── a game's settings and presets ──

/// Set `key` in `[section]`, everything else as it is.
fn set_key(text: &str, section: &str, key: &str, value: &str) -> String {
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let (mut out, mut inside, mut done): (Vec<String>, bool, bool) = (Vec::new(), false, false);
    let line = format!("{key}={value}");
    for l in text.lines() {
        let t = l.trim();
        if t.starts_with('[') && t.ends_with(']') {
            if inside && !done { while out.last().is_some_and(|x| x.trim().is_empty()) { out.pop(); } out.push(line.clone()); out.push(String::new()); done = true; }
            inside = t[1..t.len() - 1].eq_ignore_ascii_case(section);
        } else if inside && !done && t.split('=').next().is_some_and(|k| k.trim().eq_ignore_ascii_case(key)) { out.push(line.clone()); done = true; continue; }
        out.push(l.to_string());
    }
    if !done { if !inside { if !out.is_empty() { out.push(String::new()); } out.push(format!("[{section}]")); } out.push(line); }
    out.join(nl) + nl
}
fn key_of(text: &str, section: &str, key: &str) -> Option<String> {
    let mut inside = false;
    for l in text.lines().map(str::trim) {
        if l.starts_with('[') { inside = l.trim_matches(['[', ']']).eq_ignore_ascii_case(section); continue; }
        if let (true, Some((k, v))) = (inside, l.split_once('=')) { if k.trim().eq_ignore_ascii_case(key) { return Some(v.trim().to_string()); } }
    }
    None
}

/// ReShade.ini and a first preset for a game. What the player set in the game stays: only the paths are gachamod's.
pub(crate) fn make_home(data: &Path, game: &str) -> Result<PathBuf> {
    let (home, fx) = (home(data, game), effects(data));
    std::fs::create_dir_all(home.join("presets"))?;
    std::fs::create_dir_all(&fx)?;
    let ini = home.join("ReShade.ini");
    let had = crate::xxmi::read_there(&ini)?.map(|b| crate::ini::decode(&b));
    let mut t = had.clone().unwrap_or_default();
    let all = format!("{}\\**", fx.display());
    for k in ["EffectSearchPaths", "TextureSearchPaths"] { if key_of(&t, "GENERAL", k).as_deref() != Some(&all) { t = set_key(&t, "GENERAL", k, &all); } }
    if had.is_none() {
        // the first preset is empty: the picture is the game's own until the player ticks an effect
        t = set_key(&t, "GENERAL", "PresetPath", ".\\presets\\My look.ini");
        t = set_key(&t, "INPUT", "KeyOverlay", "36,0,0,0");
        t = set_key(&t, "OVERLAY", "TutorialProgress", "4");
        let first = home.join("presets").join("My look.ini");
        if !first.exists() { std::fs::write(first, "Techniques=\n")?; }
    }
    if had.as_deref() != Some(&t) { crate::xxmi::write_atomic(&ini, t.as_bytes())?; }
    Ok(home)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Preset { pub name: String, pub on: bool }
fn presets(home: &Path) -> Vec<Preset> {
    let now = std::fs::read_to_string(home.join("ReShade.ini")).ok().and_then(|t| key_of(&t, "GENERAL", "PresetPath")).unwrap_or_default().replace('/', "\\").to_lowercase();
    let mut out: Vec<Preset> = std::fs::read_dir(home.join("presets")).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ini")))
        .filter_map(|p| { let name = p.file_stem()?.to_string_lossy().into_owned(); Some(Preset { on: now.ends_with(&format!("\\{}.ini", name.to_lowercase())), name }) }).collect();
    out.sort_by_key(|p| p.name.to_lowercase());
    out
}
/// Show another preset from the next start on (in the running game, ReShade's own window switches them).
pub fn use_preset(data: &Path, game: &str, name: &str) -> Result<()> {
    let home = make_home(data, game)?;
    if !presets(&home).iter().any(|p| p.name == name) { return Err(Error::Invalid("This preset isn't there anymore".into())); }
    let ini = home.join("ReShade.ini");
    let t = std::fs::read_to_string(&ini)?;
    crate::xxmi::write_atomic(&ini, set_key(&t, "GENERAL", "PresetPath", &format!(".\\presets\\{name}.ini")).as_bytes())
}
/// The text of a preset: the list of its effects is what makes one.
pub(crate) fn is_preset(text: &str) -> bool { text.lines().any(|l| l.trim_start().starts_with("Techniques=")) }
/// After presets came with a mod or went with one: show the `new` one, or when the one in use is gone, another.
pub(crate) fn settle_preset(data: &Path, game: &str, new: Option<&str>) {
    let all = presets(&home(data, game));
    let name = match new { Some(n) => n.to_string(), None if all.iter().any(|p| p.on) => return, None => match all.first() { Some(p) => p.name.clone(), None => return } };
    if let Err(e) = use_preset(data, game, &name) { crate::logs::warn(format!("ReShade's preset {name}: {e}")); }
}
#[cfg(test)]
pub(crate) fn in_use(home: &Path) -> Option<String> { presets(home).into_iter().find(|p| p.on).map(|p| p.name) }
/// Copy a preset in and use it. Its name.
pub fn add_preset(data: &Path, game: &str, from: &Path) -> Result<String> {
    let text = std::fs::read(from).map(|b| String::from_utf8_lossy(&b).into_owned())?;
    if !is_preset(&text) { return Err(Error::Invalid("This isn't a ReShade preset".into())); }
    let home = make_home(data, game)?;
    let base = crate::install::sanitize_name(&from.file_stem().unwrap_or_default().to_string_lossy());
    let mut name = base.clone();
    for n in 2.. { let at = home.join("presets").join(format!("{name}.ini")); if !at.exists() || std::fs::read_to_string(&at).is_ok_and(|t| t == text) { break; } name = format!("{base} {n}"); }
    std::fs::write(home.join("presets").join(format!("{name}.ini")), text)?;
    use_preset(data, game, &name)?;
    Ok(name)
}

// ── in the game ──

/// What has to lie beside an Unreal game's exe for what is on.
fn wanted(data: &Path, game: &str, exe_dir: &Path, reshade: bool, opti: bool) -> Result<Vec<File>> {
    let mut out = Vec::new();
    let to = |n: &str| exe_dir.join(n.replace('/', "\\"));
    if reshade {
        // beside the exe there is only a line that says where ReShade's own folder is
        let home = make_home(data, game)?;
        let from = home.join("beside-the-game.ini");
        let text = format!("[INSTALL]\nBasePath={}\n", home.display());
        if std::fs::read_to_string(&from).ok().as_deref() != Some(&text) { crate::xxmi::write_atomic(&from, text.as_bytes())?; }
        out.push(File { to: to("ReShade.ini"), from, settings: true, sha: None });
        // with OptiScaler, that one loads ReShade: the game takes only one dxgi.dll
        out.push(File { to: to(if opti { "ReShade64.dll" } else { "dxgi.dll" }), from: reshade_dll(data), settings: false, sha: Some(RESHADE_DLL_SHA) });
    }
    if opti {
        std::fs::create_dir_all(home(data, game))?;
        let own = home(data, game).join("OptiScaler.ini");
        let t = match crate::xxmi::read_there(&own)? { Some(b) => crate::ini::decode(&b), None => std::fs::read_to_string(opti_dir(data).join("OptiScaler.ini"))? };
        let new = set_key(&t, "Plugins", "LoadReshade", if reshade { "true" } else { "false" });
        if std::fs::read_to_string(&own).ok().as_deref() != Some(&new) { crate::xxmi::write_atomic(&own, new.as_bytes())?; }
        out.push(File { to: to("OptiScaler.ini"), from: own, settings: true, sha: None });
        for (f, sha) in OPTI_FILES.iter().filter(|(f, _)| *f != "OptiScaler.ini") { out.push(File { to: to(if *f == "OptiScaler.dll" { "dxgi.dll" } else { f }), from: opti_dir(data).join(f), settings: false, sha: Some(sha) }); }
    }
    Ok(out)
}
/// OptiScaler writes its settings beside the game's exe: they come home before anything there is touched.
fn bring_settings_home(data: &Path, game: &str, exe_dir: &Path) {
    let (there, own) = (exe_dir.join("OptiScaler.ini"), home(data, game).join("OptiScaler.ini"));
    let time = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    if own.is_file() && files::ours(data, &there) && time(&there) > time(&own) && files::sha(&there) != files::sha(&own) {
        let _ = std::fs::read(&there).map(|b| crate::xxmi::write_atomic(&own, &b));
    }
}

struct Now { data: PathBuf, exe_dir: Option<PathBuf>, reshade: bool, opti: bool }
fn now(db: &crate::db::Db, game: &str) -> Result<Now> {
    Ok(Now { data: crate::pack::data_dir_of(db), exe_dir: crate::paks::exe_dir(db, game)?, reshade: reshade_on(db, game), opti: opti_on(db, game) })
}
impl Now {
    fn files(&self, game: &str) -> Result<Vec<File>> {
        match &self.exe_dir { Some(d) if way(game) == Some(Way::Folder) => wanted(&self.data, game, d, self.reshade, self.opti), _ => Ok(Vec::new()) }
    }
    fn apply(&self, game: &str) -> Result<Vec<File>> {
        if let Some(d) = &self.exe_dir { bring_settings_home(&self.data, game, d); }
        let f = self.files(game)?;
        if f.is_empty() { files::take(&self.data, &owner(game)); } else { files::put(&self.data, &owner(game), &f)?; }
        Ok(f)
    }
}
fn open(db: &crate::db::Shared) -> Result<std::sync::MutexGuard<'_, crate::db::Db>> { db.lock().map_err(|_| Error::Db("The local database is stuck after an earlier error. Restart gachamod".into())) }

/// Right before a start: the files in the game's folder, or out of it for a start without mods. What keeps them there until it runs.
pub fn before_start(db: &crate::db::Shared, game: &str, with_mods: bool) -> Result<Option<Keeper>> {
    let n = now(&*open(db)?, game)?;
    if way(game) == Some(Way::Xxmi) && n.reshade { for_xxmi(&n.data, game)?; }
    if way(game) != Some(Way::Folder) { return Ok(None); }
    if !with_mods { if let Some(d) = &n.exe_dir { bring_settings_home(&n.data, game, d); } files::take(&n.data, &owner(game)); return Ok(None); }
    let f = n.apply(game)?;
    Ok((!f.is_empty()).then(|| Keeper { data: n.data, owner: owner(game), files: f }))
}

/// The file XXMI loads: the checked one, also when something changed it since the last start.
fn for_xxmi(data: &Path, game: &str) -> Result<()> {
    let (to, b) = (make_home(data, game)?.join(XXMI_FILE), std::fs::read(reshade_dll(data))?);
    check(&b, RESHADE_DLL_SHA, "ReShade")?;
    if is(&to, RESHADE_DLL_SHA) { Ok(()) } else { crate::xxmi::write_atomic(&to, &b) }
}
/// XXMI's switch for its list follows ReShade's, as long as nothing else is on that list. The list itself is only the player's.
fn switch_in_xxmi(db: &crate::db::Db, data: &Path, game: &str, on: bool) {
    let Ok(mut c) = crate::launch::config(db, game) else { return };
    let file = home(data, game).join(XXMI_FILE);
    let Some(dll) = c.dll.as_mut().filter(|d| d.inject_libraries != on && only(&d.libraries, &file)) else { return };
    dll.inject_libraries = on;
    if let Err(e) = crate::launch::set_config(db, game, &c) { crate::logs::warn(format!("XXMI's Inject Libraries for {game}: {e}")); }
}
/// Before a reset: ReShade and OptiScaler off for every game and out of their folders. How many files a running game still holds.
pub fn leave_games(db: &crate::db::Shared) -> Result<u32> {
    let d = open(db)?;
    let data = crate::pack::data_dir_of(&d);
    for g in crate::games::all() {
        if reshade_on(&d, g.id) && way(g.id) == Some(Way::Xxmi) { switch_in_xxmi(&d, &data, g.id, false); }
        for k in ["reshade", "optiscaler"] { if on(&d, format!("{}.{k}", g.id)) { d.set_setting(&format!("{}.{k}", g.id), "0")?; } }
    }
    Ok(files::take_all(&data))
}

/// Turn one of them on or off for a game. `what`: "reshade" or "optiscaler". Its files have to be here (`get_reshade`, `get_opti`).
pub fn set(db: &crate::db::Shared, game: &str, what: &str, turn_on: bool) -> Result<Status> {
    let ok = match what { "reshade" => way(game).is_some(), "optiscaler" => scales(game), _ => false };
    if !ok { return Err(Error::Invalid("This game can't use it".into())); }
    if way(game) == Some(Way::Folder) && crate::launch::running(game) { return Err(Error::Invalid("Close the game first, then turn this on or off".into())); }
    let mut n = now(&*open(db)?, game)?;
    if way(game) == Some(Way::Folder) && n.exe_dir.is_none() { return Err(Error::NotSetUp("Pick the game folder first in Settings, Games".into())); }
    if what == "reshade" { n.reshade = turn_on; } else { n.opti = turn_on; }
    if way(game) == Some(Way::Xxmi) {
        if turn_on { for_xxmi(&n.data, game)?; }
        switch_in_xxmi(&*open(db)?, &n.data, game, turn_on);
    }
    // the files first: if another app's file is in the way, it stays off
    n.apply(game)?;
    open(db)?.set_setting(&format!("{game}.{what}"), if turn_on { "1" } else { "0" })?;
    status(db, game)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub way: Option<Way>, pub reshade: bool, pub optiscaler: bool, pub scales: bool, pub running: bool,
    pub reshade_version: &'static str, pub optiscaler_version: &'static str,
    /// The file for XXMI's list, and whether XXMI loads it.
    pub file: Option<String>, pub listed: bool,
    /// ReShade came up in the running game. None: no game runs, or it's too early to say.
    pub loaded: Option<bool>,
    pub presets: Vec<Preset>, pub home: String,
}
pub fn status(db: &crate::db::Shared, game: &str) -> Result<Status> {
    let d = open(db)?;
    let n = now(&d, game)?;
    let file = (way(game) == Some(Way::Xxmi)).then(|| home(&n.data, game).join(XXMI_FILE));
    let listed = file.as_ref().is_some_and(|f| crate::launch::config(&d, game).is_ok_and(|c| c.dll.as_ref().is_some_and(|x| x.inject_libraries && lists(&x.libraries, f))));
    Ok(Status {
        way: way(game), reshade: n.reshade, optiscaler: n.opti, scales: scales(game), running: crate::launch::running(game),
        reshade_version: RESHADE_VERSION, optiscaler_version: OPTI_VERSION, file: file.map(|f| f.display().to_string()), listed,
        loaded: n.reshade.then(|| born(game)).flatten().and_then(|t| came_up(&home(&n.data, game).join("ReShade.log"), t)),
        presets: presets(&home(&n.data, game)), home: home(&n.data, game).display().to_string(),
    })
}
/// When the running game started.
fn born(game: &str) -> Option<std::time::SystemTime> {
    let g = crate::games::def(game)?;
    crate::launch::processes().iter().filter(|p| g.process_names.iter().any(|n| p.name.eq_ignore_ascii_case(n))).filter_map(|p| crate::launch::started(p.pid)).min()
}
/// ReShade begins its log anew each time it loads.
fn came_up(log: &Path, born: std::time::SystemTime) -> Option<bool> {
    if std::fs::metadata(log).and_then(|m| m.modified()).is_ok_and(|t| t >= born) { return Some(true); }
    born.elapsed().is_ok_and(|e| e.as_secs() > 90).then_some(false)
}
fn lists(libraries: &str, file: &Path) -> bool {
    let plain = |s: &str| s.trim().trim_matches('"').replace('/', "\\").to_lowercase();
    libraries.lines().any(|l| plain(l) == plain(&file.to_string_lossy()))
}

/// `file` is on the list, and nothing else.
fn only(libraries: &str, file: &Path) -> bool { let mut l = libraries.lines().filter(|l| !l.trim().is_empty()).peekable(); l.peek().is_some() && l.all(|l| lists(l, file)) }

#[cfg(all(test, windows))]
#[path = "reshade_tests.rs"]
mod tests;
