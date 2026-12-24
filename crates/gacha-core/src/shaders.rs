//! Compiling mods' shaders before the game asks for them, so a reload in game is short. Owner: LIBRARY area.
//!
//! Each time the loader reads the mods (the game's start, the reload key) it compiles every `[CustomShader...]` file
//! again, one after another, while the game stands still: most of a reload's time with many mods. It skips a file
//! that has a compiled copy beside it with the same modified time, whatever its `cache_shaders` says. The copy of
//! `menu.hlsl` is `menu.vs_5_0.8000.bin`: the stage, then the compile flags in hex. gachamod writes those copies on a
//! thread of its own, for mods that are off too, so turning one on costs nothing later.
//!
//! Copies are written only where the real folder is in Mods or the loader's own Core: a link in Mods can lead into
//! another manager's library, and gachamod changes nothing there. They never leave with a mod (`is_copy`).
//!
//! The loader only compares the shader's own time, so one that `#include`s another file is left to the loader: its
//! copy would stay in use after the included file changed. So is one with an error in it.

use crate::db::Shared;
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

/// How long after gachamod's start the first look waits, so the start isn't slowed by it.
const AFTER_START: Duration = Duration::from_secs(10);
/// How long changes must stay quiet before a game's shaders are looked at.
const QUIET: Duration = Duration::from_secs(2);

/// The loader's name for each stage, and what it defines while compiling it.
const STAGES: &[(&str, &str)] = &[
    ("vs", "VERTEX_SHADER"), ("hs", "HULL_SHADER"), ("ds", "DOMAIN_SHADER"),
    ("gs", "GEOMETRY_SHADER"), ("ps", "PIXEL_SHADER"), ("cs", "COMPUTE_SHADER"),
];
/// The names a section's `flags =` can list, with Direct3D's value for each.
const FLAGS: &[(&str, u32)] = &[
    ("debug", 1), ("skip_validation", 1 << 1), ("skip_optimization", 1 << 2), ("pack_matrix_row_major", 1 << 3),
    ("pack_matrix_column_major", 1 << 4), ("partial_precision", 1 << 5), ("force_vs_software_no_opt", 1 << 6),
    ("force_ps_software_no_opt", 1 << 7), ("no_preshader", 1 << 8), ("avoid_flow_control", 1 << 9),
    ("prefer_flow_control", 1 << 10), ("enable_strictness", 1 << 11), ("enable_backwards_compatibility", 1 << 12),
    ("ieee_strictness", 1 << 13), ("optimization_level0", 1 << 14), ("optimization_level1", 0),
    ("optimization_level2", (1 << 14) | (1 << 15)), ("optimization_level3", 1 << 15), ("warnings_are_errors", 1 << 18),
    ("resources_may_alias", 1 << 19), ("enable_unbounded_descriptor_tables", 1 << 20), ("all_resources_bound", 1 << 21),
];
/// What the loader compiles with when a section has no `flags =`.
const DEFAULT_FLAGS: u32 = 1 << 15;

/// A compiled copy, by its name (also while it is being written): a scan has nothing to read in one.
pub(crate) fn is_compiled(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    l.contains("s_5_0.") && (l.ends_with(".bin") || l.ends_with(".bin.gachamod-tmp"))
}

/// A compiled copy whose shader is beside it, so it can be made again: packs and drags leave it out. One without its
/// shader came with the mod and stays with it.
pub fn is_copy(path: &Path) -> bool {
    let name = path.file_name().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
    // "menu.vs_5_0.8000.bin" is made from "menu.hlsl" or "menu.txt"
    is_compiled(&name) && name.rfind("s_5_0.").and_then(|at| name.get(..at.checked_sub(2)?))
        .is_some_and(|stem| ["hlsl", "txt"].iter().any(|ext| path.with_file_name(format!("{stem}.{ext}")).is_file()))
}

/// One shader a section names: compiled once for each stage and set of flags.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Shader { file: PathBuf, stage: usize, flags: u32 }

impl Shader {
    /// Where the loader looks for its compiled copy.
    fn copy(&self) -> PathBuf {
        let stem = self.file.file_stem().unwrap_or_default().to_string_lossy();
        self.file.with_file_name(format!("{stem}.{}_5_0.{:x}.bin", STAGES[self.stage].0, self.flags))
    }
}

/// The shaders an ini's `[CustomShader...]` sections name, looked for the way the loader does: beside the ini, then
/// from the loader's folder.
fn shaders_in(ini: &Path, importer: &Path) -> Vec<Shader> {
    let Ok(text) = crate::ini::read_text(ini, crate::ini::FULL_MAX) else { return Vec::new() };
    if !text.to_ascii_lowercase().contains("customshader") { return Vec::new(); }
    let beside = ini.parent().unwrap_or(importer);
    let mut out = Vec::new();
    for s in crate::ini::parse(&text).sections.iter().filter(|s| s.lower.starts_with("customshader")) {
        let flags = match s.first("flags") {
            None => Some(DEFAULT_FLAGS),
            Some(names) => names.split_whitespace().try_fold(0, |all, n| {
                FLAGS.iter().find(|(name, _)| n.eq_ignore_ascii_case(name)).map(|(_, bit)| all | bit)
            }),
        };
        let Some(flags) = flags else { continue };
        for (stage, (key, _)) in STAGES.iter().enumerate() {
            let Some(rel) = s.first(key).filter(|v| !v.is_empty() && !v.eq_ignore_ascii_case("null") && !crate::ini::rooted(v)) else { continue };
            let rel = rel.replace('\\', "/");
            if let Some(file) = [beside, importer].iter().map(|d| d.join(&rel)).find(|f| f.is_file()) { out.push(Shader { file, stage, flags }); }
        }
    }
    out
}

fn modified(path: &Path) -> Option<SystemTime> { std::fs::metadata(path).ok()?.modified().ok() }

/// Write the compiled copies missing for `game`: the loader's own shaders, then its mods', those that are on first.
/// `failed` keeps what can't be compiled, so it is tried again only once the file changes. Returns how many it wrote.
fn prepare(game: &str, importer: &Path, mods: &Path, failed: &mut HashSet<(PathBuf, SystemTime)>) -> usize {
    let homes = [importer.join("Core"), mods.to_path_buf()];
    let mut inis: Vec<PathBuf> = homes.iter().flat_map(|d| walkdir::WalkDir::new(d).follow_links(false).into_iter().flatten())
        .filter(|e| e.file_type().is_file() && crate::library::is_ini(&e.file_name().to_string_lossy()))
        .map(|e| e.into_path()).collect();
    let off = |p: &PathBuf| p.strip_prefix(mods).is_ok_and(|rel| rel.iter().any(|n| crate::library::is_disabled_name(&n.to_string_lossy())));
    inis.sort_by_cached_key(off);
    let real: Vec<PathBuf> = homes.iter().filter_map(|d| std::fs::canonicalize(d).ok()).collect();
    let ours = |file: &Path| file.parent().and_then(|d| std::fs::canonicalize(d).ok()).is_some_and(|d| real.iter().any(|home| d.starts_with(home)));
    let mut done = 0;
    for shader in inis.iter().flat_map(|i| shaders_in(i, importer)) {
        let copy = shader.copy();
        let Some(time) = modified(&shader.file) else { continue };
        if modified(&copy) == Some(time) || failed.contains(&(copy.clone(), time)) || !ours(&shader.file) { continue; }
        // an install, a toggle or a scan of this game goes first
        while crate::watch::held(game) { std::thread::sleep(QUIET); }
        let written = std::fs::read(&shader.file).ok().and_then(|text| compile(&text, shader.stage, shader.flags))
            .and_then(|code| crate::xxmi::write_atomic(&copy, &code).ok())
            // until its time matches, the loader passes the copy over
            .and_then(|_| std::fs::File::options().write(true).open(&copy).and_then(|f| f.set_modified(time)).ok());
        if written.is_some() { done += 1; } else { failed.insert((copy, time)); }
    }
    done
}

/// Direct3D's compiler, as the loader calls it. None when the shader has an error or includes another file.
#[cfg(windows)]
fn compile(text: &[u8], stage: usize, flags: u32) -> Option<Vec<u8>> {
    use std::ffi::{c_void, CString};
    use std::sync::OnceLock;
    use windows::core::Interface;
    use windows::Win32::Graphics::Direct3D::ID3DBlob;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};

    #[repr(C)]
    struct Macro { name: *const u8, value: *const u8 }
    type Compile = unsafe extern "system" fn(*const c_void, usize, *const u8, *const Macro, *const c_void, *const u8, *const u8, u32, u32,
        *mut *mut c_void, *mut *mut c_void) -> i32;
    static COMPILE: OnceLock<Option<Compile>> = OnceLock::new();
    // Windows' own copy only: the one in the loader's folder could be anybody's
    let call = (*COMPILE.get_or_init(|| unsafe {
        let name: Vec<u16> = "d3dcompiler_47.dll\0".encode_utf16().collect();
        let dll = LoadLibraryExW(name.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if dll.is_null() { return None; }
        GetProcAddress(dll, c"D3DCompile".as_ptr().cast()).map(|f| std::mem::transmute::<unsafe extern "system" fn() -> isize, Compile>(f))
    }))?;
    let (short, define) = STAGES[stage];
    let (define, target) = (CString::new(define).ok()?, CString::new(format!("{short}_5_0")).ok()?);
    let macros = [Macro { name: define.as_ptr().cast(), value: c"".as_ptr().cast() }, Macro { name: std::ptr::null(), value: std::ptr::null() }];
    let (mut code, mut errors) = (std::ptr::null_mut(), std::ptr::null_mut());
    // SAFETY: every pointer outlives the call, and both blobs come back null or owned by us
    unsafe {
        let hr = call(text.as_ptr().cast(), text.len(), std::ptr::null(), macros.as_ptr(), std::ptr::null(), c"main".as_ptr().cast(),
            target.as_ptr().cast(), flags, 0, &mut code, &mut errors);
        if !errors.is_null() { drop(ID3DBlob::from_raw(errors)); }
        if code.is_null() { return None; }
        let blob = ID3DBlob::from_raw(code);
        (hr >= 0).then(|| std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize()).to_vec())
    }
}

#[cfg(not(windows))]
fn compile(_: &[u8], _: usize, _: u32) -> Option<Vec<u8>> { None }

static WORKER: Mutex<Option<Sender<String>>> = Mutex::new(None);

/// `game`'s mods changed: compile what's new once things are quiet. Cheap, and does nothing before `start`.
pub fn later(game: &str) {
    if let Some(tx) = WORKER.lock().unwrap_or_else(|e| e.into_inner()).as_ref() { let _ = tx.send(game.to_string()); }
}

/// Start the thread that compiles, beginning with every game's mods as they are.
pub fn start(db: Shared) {
    if cfg!(not(windows)) { return; }
    let (tx, rx) = channel::<String>();
    {
        let mut w = WORKER.lock().unwrap_or_else(|e| e.into_inner());
        if w.is_some() { return; }
        *w = Some(tx);
    }
    // Direct3D's compiler goes deep on a long shader: the 2 MB a thread gets by default is little
    let _ = std::thread::Builder::new().name("shaders".into()).stack_size(16 << 20).spawn(move || {
        #[cfg(windows)]
        unsafe {
            use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_LOWEST};
            SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST);
        }
        std::thread::sleep(AFTER_START);
        let mut failed = HashSet::new();
        let mut games: BTreeSet<String> = crate::games::GAMES.iter().map(|g| g.id.to_string()).collect();
        loop {
            loop {
                match rx.recv_timeout(QUIET) {
                    Ok(g) => { games.insert(g); }
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
            for game in std::mem::take(&mut games) {
                let dirs = db.lock().ok().and_then(|d| Some((crate::games::importer_dir(&d, &game).ok()?, crate::games::mods_dir(&d, &game).ok()?)));
                let Some((importer, mods)) = dirs else { continue };
                let n = prepare(&game, &importer, &mods, &mut failed);
                if n > 0 { crate::logs::info(format!("Compiled {n} mod shaders for {game} ahead of the next reload")); }
            }
            match rx.recv() {
                Ok(g) => { games.insert(g); }
                Err(_) => return,
            }
        }
    });
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::fs;

    const GOOD: &str = "#ifdef VERTEX_SHADER\nfloat4 main(uint i : SV_VertexID) : SV_Position { return i; }\n#endif\n#ifdef PIXEL_SHADER\nfloat4 main() : SV_Target0 { return 1; }\n#endif\n";

    fn write(dir: &Path, rel: &str, text: &str) -> PathBuf {
        let p = dir.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, text).unwrap();
        p
    }

    /// The compiled copies under `dir`, as paths from it.
    fn copies(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> = walkdir::WalkDir::new(dir).into_iter().flatten().filter(|e| is_compiled(&e.file_name().to_string_lossy()))
            .map(|e| e.path().strip_prefix(dir).unwrap().to_string_lossy().replace('\\', "/")).collect();
        v.sort();
        v
    }

    fn run(dir: &Path) -> usize { prepare("zzz", dir, &dir.join("Mods"), &mut HashSet::new()) }

    #[test]
    fn writes_the_copies_the_loader_looks_for() {
        let d = tempfile::tempdir().unwrap();
        let hlsl = write(d.path(), "Mods/Ellen/menu/draw.v2.hlsl", GOOD);
        write(d.path(), "Mods/Ellen/mod.ini", "[CustomShaderMenu]\nvs = menu\\draw.v2.hlsl\nPS = menu\\draw.v2.hlsl\ngs = null\n");
        write(d.path(), "Mods/DISABLED Jane/a.hlsl", GOOD);
        write(d.path(), "Mods/DISABLED Jane/mod.ini", "[customshaderx]\nflags = Skip_Optimization all_resources_bound\nps = a.hlsl\n");
        write(d.path(), "Core/lib/shared.hlsl", GOOD);
        write(d.path(), "Core/main.ini", "[CustomShaderCore]\nps = Core\\lib\\shared.hlsl\n");
        assert_eq!(run(d.path()), 4);
        assert_eq!(copies(d.path()), ["Core/lib/shared.ps_5_0.8000.bin", "Mods/DISABLED Jane/a.ps_5_0.200004.bin",
            "Mods/Ellen/menu/draw.v2.ps_5_0.8000.bin", "Mods/Ellen/menu/draw.v2.vs_5_0.8000.bin"]);
        let copy = d.path().join("Mods/Ellen/menu/draw.v2.vs_5_0.8000.bin");
        assert_eq!(modified(&copy), modified(&hlsl), "the loader takes a copy only with the shader's own time");
        assert!(fs::read(&copy).unwrap().starts_with(b"DXBC"));
        assert_eq!(run(d.path()), 0, "nothing left to do");
    }

    #[test]
    fn a_changed_shader_is_compiled_again() {
        let d = tempfile::tempdir().unwrap();
        let hlsl = write(d.path(), "Mods/Ellen/a.hlsl", GOOD);
        write(d.path(), "Mods/Ellen/mod.ini", "[CustomShaderA]\nps = a.hlsl\n");
        assert_eq!(run(d.path()), 1);
        let copy = d.path().join("Mods/Ellen/a.ps_5_0.8000.bin");
        let old = fs::read(&copy).unwrap();
        fs::write(&hlsl, GOOD.replace("return 1", "return 0.25")).unwrap();
        fs::File::options().write(true).open(&hlsl).unwrap().set_modified(SystemTime::now() + Duration::from_secs(60)).unwrap();
        assert_eq!(run(d.path()), 1);
        assert_ne!(fs::read(&copy).unwrap(), old);
        assert_eq!(modified(&copy), modified(&hlsl));
    }

    #[test]
    fn what_only_the_loader_can_judge_is_left_to_it() {
        let d = tempfile::tempdir().unwrap();
        write(d.path(), "Mods/Ellen/part.hlsl", "#define ONE 1\n");
        write(d.path(), "Mods/Ellen/includes.hlsl", &format!("#include \"part.hlsl\"\n{GOOD}"));
        write(d.path(), "Mods/Ellen/broken.hlsl", "float4 main( {");
        write(d.path(), "Mods/Ellen/fine.hlsl", GOOD);
        let rooted = d.path().join("Mods/Ellen/fine.hlsl");
        write(d.path(), "Mods/Ellen/mod.ini", &format!("[CustomShaderA]\nps = includes.hlsl\n[CustomShaderB]\nps = broken.hlsl\n\
            [CustomShaderC]\nps = gone.hlsl\n[CustomShaderD]\nflags = some_new_flag\nps = fine.hlsl\n[CustomShaderE]\nps = {}\n\
            [CustomShaderF]\nps = \\\\host\\share\\x.hlsl\n[TextureOverrideG]\nps = fine.hlsl\n", rooted.display()));
        let mut failed = HashSet::new();
        assert_eq!(prepare("zzz", d.path(), &d.path().join("Mods"), &mut failed), 0);
        assert!(copies(d.path()).is_empty());
        assert_eq!(failed.len(), 2, "an include and an error aren't tried again until the file changes");
    }

    fn link(at: &Path, to: &Path) {
        // mklink takes a forward slash for an option
        let win = |p: &Path| p.to_string_lossy().replace('/', "\\");
        assert!(std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(win(at)).arg(win(to)).output().unwrap().status.success());
    }

    #[test]
    fn nothing_is_written_through_a_link_out_of_mods() {
        let d = tempfile::tempdir().unwrap();
        let (loader, library) = (d.path().join("ZZMI"), d.path().join("Other Manager"));
        let ini = "[CustomShaderA]\nps = a.hlsl\n";
        write(&library, "Jane/a.hlsl", GOOD);
        write(&library, "Jane/mod.ini", ini);
        write(&loader, "Mods/Ellen/a.hlsl", GOOD);
        write(&loader, "Mods/Ellen/mod.ini", "[CustomShaderA]\nps = a.hlsl\n[CustomShaderB]\nvs = ..\\Jane\\a.hlsl\n\
            [CustomShaderC]\ncs = ..\\..\\..\\Other Manager\\Jane\\a.hlsl\n");
        link(&loader.join("Mods/Jane"), &library.join("Jane"));
        link(&loader.join("Mods/Ellen again"), &loader.join("Mods/Ellen"));
        assert_eq!(run(&loader), 1);
        assert!(copies(&library).is_empty(), "another manager's library stays as it is");
        assert!(loader.join("Mods/Ellen/a.ps_5_0.8000.bin").is_file());
        // a Mods folder that is itself a link is the player's own choice of place
        let (moved, elsewhere) = (d.path().join("SRMI"), d.path().join("D/Mods"));
        write(&elsewhere, "Acheron/a.hlsl", GOOD);
        write(&elsewhere, "Acheron/mod.ini", ini);
        fs::create_dir_all(&moved).unwrap();
        link(&moved.join("Mods"), &elsewhere);
        assert_eq!(run(&moved), 1);
        assert_eq!(copies(&elsewhere), ["Acheron/a.ps_5_0.8000.bin"]);
    }

    #[test]
    fn a_copy_is_one_only_with_its_shader() {
        let d = tempfile::tempdir().unwrap();
        for f in ["Menu.hlsl", "eyes.v2.txt", "menu.vs_5_0.8000.bin", "eyes.v2.PS_5_0.8000.bin", "alone.cs_5_0.8000.bin", "Body.bin", "s_5_0.bin"] { write(d.path(), f, "x"); }
        let mut found: Vec<String> = fs::read_dir(d.path()).unwrap().flatten().filter(|e| is_copy(&e.path())).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        found.sort();
        assert_eq!(found, ["eyes.v2.PS_5_0.8000.bin", "menu.vs_5_0.8000.bin"]);
    }
}
