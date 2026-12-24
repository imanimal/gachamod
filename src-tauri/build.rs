//! Tauri's build step, and the marketplace bundled into the app: every JSON file in `../marketplace` is embedded, so
//! the Add-ons screen has a marketplace before one is published online and when GitHub cannot be reached
//! (src/commands/addons.rs uses it only when there is no online or saved copy).
use std::fmt::Write as _;
use std::path::Path;

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../marketplace");
    // cargo takes a folder that isn't there for one that changed, and would build the app again at every start
    let watch = |p: &Path| if p.exists() { println!("cargo:rerun-if-changed={}", p.display()) };
    println!("cargo:rerun-if-changed=build.rs");
    watch(&root);
    let mut files = Vec::new();
    for sub in ["", "themes", "extensions"] {
        let dir = if sub.is_empty() { root.clone() } else { root.join(sub) };
        watch(&dir);
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| x == "json") && p.is_file() {
                let name = p.file_name().unwrap().to_string_lossy().into_owned();
                let rel = if sub.is_empty() { name } else { format!("{sub}/{name}") };
                println!("cargo:rerun-if-changed={}", p.display());
                files.push((rel, p.canonicalize().unwrap_or(p)));
            }
        }
    }
    files.sort();
    let mut out = String::from("/// The marketplace as it was when this app was built: (path in the folder, file text).\npub static BUNDLED: &[(&str, &str)] = &[\n");
    for (rel, p) in &files { let _ = writeln!(out, "    ({rel:?}, include_str!({:?})),", p.to_string_lossy()); }
    out.push_str("];\n");
    std::fs::write(Path::new(&std::env::var("OUT_DIR").unwrap()).join("market_bundle.rs"), out).expect("write the marketplace bundle");
    first_tips();
    tauri_build::build()
}

/// The tips the first screen can draw by itself (src/firstscreen.rs), in every language, from the page's catalogs.
fn first_tips() {
    const TIPS: [&str; 4] = [
        "[Ctrl+K] searches the whole app. Or just start typing", "Paste a GameBanana link anywhere to open it here",
        "[Ctrl+Tab] switches to your next game", "Press [F1] to see every shortcut",
    ];
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/lib/i18n");
    let mut out = format!("static TIPS: &[(&str, &[&str])] = &[(\"en\", &{TIPS:?}),\n");
    for lang in ["zh-CN", "zh-TW", "ja", "ko", "es", "pt-BR", "ru"] {
        let file = dir.join(format!("{lang}.json"));
        // the catalogs change all the time while somebody works on the texts; four tips can be a build behind there
        if std::env::var("PROFILE").is_ok_and(|p| p == "release") { println!("cargo:rerun-if-changed={}", file.display()); }
        let words: serde_json::Value = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let list: Vec<&str> = TIPS.iter().map(|t| words[*t].as_str().unwrap_or(t)).collect();
        let _ = writeln!(out, "    ({lang:?}, &{list:?}),");
    }
    out.push_str("];\n");
    std::fs::write(Path::new(&std::env::var("OUT_DIR").unwrap()).join("first_tips.rs"), out).expect("write the first screen's tips");
}
