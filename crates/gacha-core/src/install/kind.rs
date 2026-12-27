//! What a download is when nothing in it is a mod for the game's loader. About one file in twenty on GameBanana's mod
//! pages is one of these: textures for a mod, a Blender file, a program, the game's own sound files, a mod for another
//! loader. Put in Mods they do nothing, so the player gets one line that says what it is and what to do instead. The rule
//! was checked by hand against every such file among 8,365 archives.

use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// Made for another mod loader or tool, by its name.
    OtherLoader(&'static str),
    ReShade,
    /// The game's own settings (Unreal's Engine.ini).
    GameSettings,
    /// Blender scenes, 3D models, frame dumps and image projects, for making mods.
    Editing,
    Program,
    /// Files of the game itself: sounds, asset bundles.
    GameFiles,
    /// d3dx.ini, d3d11.dll and the like.
    LoaderFiles,
    SpecialK,
    /// Textures, meshes or shaders that belong into another mod's folder.
    ModFiles,
    Pictures,
    Text,
}

impl Kind {
    /// What it is and where it belongs, for the kinds where that is always the same.
    pub(super) fn line(self) -> Option<String> {
        Some(match self {
            Kind::OtherLoader(l) => format!("This mod is made for {l}, another way to load mods, so the mod loader can't use it. The mod's page says how to install it"),
            Kind::ReShade => "This file is for ReShade, not a mod. ReShade loads it from the game's folder".into(),
            Kind::Editing => "It only has files for editing the mod (like a .blend file), nothing the game loads. Install another file from the mod's download page".into(),
            Kind::Program => "This is a program or script, and gachamod never runs those. The mod's page says what it does".into(),
            Kind::SpecialK => "These textures are for Special K, not for the mod loader. They go in Special K's folder for this game, under SK_Res\\inject\\textures".into(),
            Kind::Pictures => "Only pictures inside, nothing the game loads".into(),
            Kind::Text => "Only a text file inside. The mod itself is somewhere else, and the text or the mod's page says where".into(),
            Kind::GameFiles => "These files are for the game's own folder, and gachamod can't tell where in it. The mod's page says where they go".into(),
            Kind::ModFiles | Kind::GameSettings | Kind::LoaderFiles => return None,
        })
    }
}

/// The same for a folder that sits in Mods, where older versions put such files (Problems, ini.rs).
pub(crate) fn what_it_is(dir: &Path) -> Option<String> { kind_of(dir)?.line() }

const PROGRAM_EXT: &[&str] = &["exe", "msi", "py", "pyw", "jar", "ahk", "reg"];
const SCRIPT_EXT: &[&str] = &["bat", "cmd", "ps1", "sh", "vbs", "lua"];
const GAME_EXT: &[&str] = &["pck", "bundle", "assets", "ress", "acb", "awb", "bnk", "wem", "pak", "ucas", "utoc", "usm", "uasset", "uexp", "bytes", "blk"];
/// Textures and models a mod's ini loads, and the shaders it runs.
pub(super) const PART_EXT: &[&str] = &["dds", "buf", "ib", "vb", "hlsl", "hlsli"];
const PICTURE_EXT: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "bmp", "ico", "svg", "avif", "mp4", "webm"];

/// What an ini is for, by its sections.
#[derive(Clone, Copy, PartialEq, Eq)]
enum IniSort { Mod, Eff, ReShade, Unreal, Other }

fn ini_sort(f: &Path) -> IniSort {
    // the kinds of section 3DMigoto knows
    const MIGOTO: &[&str] = &["textureoverride", "shaderoverride", "commandlist", "customshader", "resource", "constants", "present", "key", "preset", "include", "shaderregex", "clearrendertarget", "clearunordered", "builtin"];
    // one that is too big or can't be read counts as a mod's: installing goes on as before
    let Ok(text) = crate::ini::read_text(f, crate::ini::FULL_MAX) else { return IniSort::Mod };
    let ini = crate::ini::parse(&text);
    let named: Vec<&str> = ini.sections.iter().map(|s| s.lower.as_str()).filter(|s| !s.is_empty()).collect();
    if ini.sections.iter().any(|s| s.lower == "mod" && (s.first("format").is_some() || s.first("controls").is_some())) { return IniSort::Eff; }
    // a preset whose effects are all as their author set them has only the list
    if named.is_empty() && crate::reshade::is_preset(&text) { return IniSort::ReShade; }
    if named.is_empty() || named.iter().any(|s| MIGOTO.iter().any(|m| s.starts_with(m))) || ini.sections[0].first("namespace").is_some() { return IniSort::Mod; }
    let top = |k: &str| ini.sections.iter().any(|s| s.first(k).is_some());
    if named.iter().any(|s| s.ends_with(".fx")) || ["techniques", "techniquesorting", "preprocessordefinitions", "effectsearchpaths"].iter().any(|k| top(k)) { return IniSort::ReShade; }
    if named.iter().any(|s| s.starts_with("/script/") || *s == "systemsettings" || s.ends_with(" deviceprofile")) { return IniSort::Unreal; }
    IniSort::Other
}

/// The mods for Endfield Framework in the unpacked files: folders with an ini of its kind. Its `state.ini` keeps the player's choices.
pub(super) fn eff_mods(staging: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = all_files(staging).into_iter().filter(|f| is_mod_ini(f) && !name_of(f).eq_ignore_ascii_case("state.ini") && ini_sort(f) == IniSort::Eff).filter_map(|f| f.parent().map(Path::to_path_buf)).collect();
    v.dedup();
    // one in another's folder is a part of that one
    let all = v.clone();
    v.retain(|d| !all.iter().any(|o| o != d && d.starts_with(o)));
    v
}

/// Leftovers of the packing PC or the author's project folder.
fn junk(rel: &str) -> bool {
    let l = rel.to_ascii_lowercase();
    let file = l.rsplit('/').next().unwrap_or(&l);
    l.split('/').any(|p| matches!(p, "__macosx" | ".git" | ".vs" | ".idea")) || file.starts_with("._") || file.starts_with(".gachamod")
        || matches!(file, "desktop.ini" | "thumbs.db" | ".ds_store")
}

/// A file of a frame dump: `000015-ib=5c12bc23-vs=4b25465daccfde2a.txt`, or the hash list that comes with one.
fn is_dump(name: &str) -> bool {
    let hex = |s: &str| s.chars().take_while(char::is_ascii_hexdigit).count() >= 8;
    name == "hash.json" || ["-ib=", "-vb0=", "-vb1=", "-vs=", "-ps=", "-cb0="].iter().any(|k| name.split_once(k).is_some_and(|(_, r)| hex(r)))
}

/// A texture named the way Special K looks for it: eight hex digits, maybe after "Uncompressed_".
fn is_special_k(name: &str) -> bool {
    let n = name.strip_prefix("uncompressed_").unwrap_or(name);
    n.strip_suffix(".dds").is_some_and(|h| h.len() == 8 && h.chars().all(|c| c.is_ascii_hexdigit()))
}

/// A file of the game itself, by its name.
pub(super) fn is_game_file(f: &Path) -> bool { GAME_EXT.contains(&ext_of(f).as_str()) }

/// Folders of the loader itself, inside its own folder. "Devs" has notes for making mods, and a 3D glasses pack has a second
/// "ShaderFixesDM".
const LOADER_DIRS: &[&str] = &["core", "shaderfixes", "shaderfixesdm", "shadercache", "shaderfromgame", "devs"];

/// Files for Genshin that every copy of GIMI has, packed for whatever game.
const STOCK: &[&str] = &["shaderfixes/653c63ba4a73ca8b-vs_replace.txt", "mods/buffervalues/healthbar.ini"];

/// `f`, a file in the author's copy of the loader at `d`, belongs to that loader rather than to a mod in it.
fn of_loader(d: &Path, f: &Path) -> bool {
    let rel = rel_key(d, f).to_ascii_lowercase();
    STOCK.contains(&rel.as_str()) || rel.split_once('/').is_none_or(|(first, _)| LOADER_DIRS.contains(&first))
}

/// True when the archive has a mod for the loader: an ini it would load, outside the folders that never go in Mods and the
/// author's own copy of the loader. A folder of gachamod's own (with its details file) counts too.
pub(super) fn has_mod(staging: &Path) -> bool {
    let loaders = loaders(staging);
    let files = all_files(staging);
    if files.iter().any(|f| name_of(f) == crate::model::SIDECAR_FILE) { return true; }
    let sorts: Vec<IniSort> = files.iter().filter(|f| is_mod_ini(f) && !rel_key(staging, f).split('/').any(skipped) && !loaders.iter().any(|d| f.starts_with(d) && of_loader(d, f))).map(|f| ini_sort(f)).collect();
    // an ini with sections nobody knows is a mod's as well, unless it came with a program or another loader's mod and
    // holds their settings
    let program = files.iter().any(|f| { let e = ext_of(f); e == "dll" || e.starts_with("addon") || PROGRAM_EXT.contains(&e.as_str()) || SCRIPT_EXT.contains(&e.as_str()) });
    sorts.contains(&IniSort::Mod) || (!sorts.is_empty() && !program && sorts.iter().all(|s| *s == IniSort::Other))
}

/// The folders that are a copy of the mod loader: d3dx.ini with its d3d11.dll beside it.
fn loaders(staging: &Path) -> Vec<PathBuf> {
    walkdir::WalkDir::new(staging).max_depth(4).into_iter().flatten().filter(|e| e.file_type().is_dir()).map(|e| e.into_path())
        .filter(|d| d.join("d3dx.ini").is_file() && (d.join("d3d11.dll").is_file() || d.join("nvapi64.dll").is_file())).collect()
}

pub(super) fn is_loader_copy(staging: &Path) -> bool { !loaders(staging).is_empty() }

/// What the unpacked files are, when `has_mod` is false and no shader fixes are among them. None when nothing tells.
pub(super) fn kind_of(staging: &Path) -> Option<Kind> {
    let files: Vec<(PathBuf, String)> = all_files(staging).into_iter().map(|f| { let r = rel_key(staging, &f); (f, r) }).filter(|(_, r)| !junk(r)).collect();
    if files.iter().any(|(f, _)| ARCHIVE_EXT.contains(&ext_of(f).as_str())) { return None; }
    let sorts: Vec<IniSort> = files.iter().filter(|(f, _)| is_mod_ini(f)).map(|(f, _)| ini_sort(f)).collect();
    for (s, k) in [(IniSort::Eff, Kind::OtherLoader("Endfield Framework (EFF)")), (IniSort::ReShade, Kind::ReShade), (IniSort::Unreal, Kind::GameSettings)] {
        if sorts.contains(&s) { return Some(k); }
    }
    let names: Vec<String> = files.iter().map(|(f, _)| name_of(f).to_ascii_lowercase()).collect();
    let exts: Vec<String> = files.iter().map(|(f, _)| ext_of(f)).collect();
    let any = |list: &[&str]| exts.iter().any(|e| list.contains(&e.as_str()));
    let loader_file = |n: &str| LOADER_FILES.contains(&n);
    if names.iter().any(|n| n == "overtone.mod.toml") || files.iter().any(|(_, r)| r.split('/').any(|p| p.eq_ignore_ascii_case(".overtone"))) { return Some(Kind::OtherLoader("Timbre")); }
    for (e, k) in [("bem", "Better Endfield"), ("zzar", "ZZAR"), ("gicr", "XXCR")] {
        if any(&[e]) { return Some(Kind::OtherLoader(k)); }
    }
    if any(&["addon64", "addon32", "fx", "fxh"]) { return Some(Kind::ReShade); }
    if any(&["blend", "blend1", "blend2"]) || names.iter().any(|n| is_dump(n)) { return Some(Kind::Editing); }
    if any(PROGRAM_EXT) { return Some(Kind::Program); }
    if any(GAME_EXT) { return Some(Kind::GameFiles); }
    if any(&["dll"]) { return Some(if names.iter().filter(|n| n.ends_with(".dll")).all(|n| loader_file(n)) { Kind::LoaderFiles } else { Kind::Program }); }
    if any(PART_EXT) {
        let parts = names.iter().zip(&exts).filter(|(_, e)| PART_EXT.contains(&e.as_str()));
        return Some(if parts.into_iter().all(|(n, _)| is_special_k(n)) { Kind::SpecialK } else { Kind::ModFiles });
    }
    if any(SCRIPT_EXT) { return Some(Kind::Program); }
    if names.iter().any(|n| loader_file(n)) { return Some(Kind::LoaderFiles); }
    if any(EDITING_EXT) { return Some(Kind::Editing); }
    if any(PICTURE_EXT) { return Some(Kind::Pictures); }
    (!files.is_empty()).then_some(Kind::Text)
}

/// Remove what a Mac adds to an archive: `__MACOSX/` and `._mod.ini`, which the loader would read as an ini.
pub(super) fn drop_mac_files(staging: &Path) {
    let odd = |n: &str| n.starts_with("._") || n.eq_ignore_ascii_case("__macosx") || n.eq_ignore_ascii_case("_macosx");
    let found: Vec<PathBuf> = walkdir::WalkDir::new(staging).min_depth(1).into_iter().flatten().filter(|e| odd(&e.file_name().to_string_lossy())).map(|e| e.into_path()).collect();
    for p in found { let _ = if p.is_dir() { fs::remove_dir_all(&p) } else { fs::remove_file(&p) }; }
}

/// Take the author's own copy of the mod loader out of the unpacked files. Its Mods folder stays, and so do other folders
/// beside it, which may be mods. None without one, else the shaders the author put in it: made for that loader's version
/// and settings, so they aren't added to the player's, but the player is told.
pub(super) fn drop_loader(staging: &Path) -> Option<Vec<String>> {
    let found = loaders(staging);
    let mut own = Vec::new();
    for d in &found {
        for f in all_files(d).iter().filter(|f| of_loader(d, f) && !name_of(f).starts_with(".gachamod")) {
            let (n, rel) = (name_of(f), rel_key(d, f).to_ascii_lowercase());
            if is_shader_name(&n) && !STOCK.contains(&rel.as_str()) { own.push(n); }
            let _ = fs::remove_file(f);
        }
        for e in LOADER_DIRS.iter().map(|n| d.join(n)).filter(|e| e.is_dir()) { let _ = fs::remove_dir_all(e); }
        own.sort();
    }
    (!found.is_empty()).then_some(own)
}
