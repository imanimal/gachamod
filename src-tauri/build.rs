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
    command_list();
    tauri_build::build()
}

/// Every #[tauri::command] with its arguments and the first line of what is written over it, as commands.json for
/// `gachamod-cli commands` (src/cli.rs).
fn command_list() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    println!("cargo:rerun-if-changed={}", src.display());
    let (mut files, mut dirs) = (Vec::new(), vec![src]);
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() { dirs.push(p); } else if p.extension().is_some_and(|x| x == "rs") { files.push(p); }
        }
    }
    let mut list = Vec::new();
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap_or_default().replace("\r\n", "\n");
        for at in text.match_indices("#[tauri::command").map(|(i, _)| i).filter(|i| *i == 0 || text[..*i].ends_with('\n')) {
            // the lines over the command, or between it and its name
            let over: Vec<&str> = { let mut l: Vec<&str> = text[..at].lines().rev().take_while(|l| l.starts_with("///")).collect(); l.reverse(); l };
            let Some(name_at) = text[at..].find("fn ").map(|i| at + i + 3) else { continue };
            let between = text[at..name_at].lines().filter(|l| l.starts_with("///"));
            let about = over.into_iter().chain(between).map(|l| l.trim_start_matches('/').trim()).collect::<Vec<_>>().join(" ");
            let Some(open) = text[name_at..].find('(').map(|i| name_at + i) else { continue };
            let name = text[name_at..open].trim();
            let mut deep = 0;
            let close = text[open..].char_indices().find(|(_, c)| { match c { '(' => deep += 1, ')' => deep -= 1, _ => {} } deep == 0 }).map_or(open, |(i, _)| open + i);
            list.push((name.to_string(), about, args_of(&text[open + 1..close])));
        }
    }
    list.sort_by(|a, b| a.0.cmp(&b.0));
    let json: Vec<serde_json::Value> = list.into_iter().map(|(name, about, args)| serde_json::json!({ "name": name, "about": about, "args": args })).collect();
    std::fs::write(Path::new(&std::env::var("OUT_DIR").unwrap()).join("commands.json"), serde_json::to_string(&json).unwrap()).expect("write the list of commands");
}

/// "st: State<'_, AppState>, turn_off: Option<bool>" as [{ name: "turnOff", type: "true or false, or left out" }]: what the
/// caller gives, not what Tauri fills in.
fn args_of(list: &str) -> Vec<serde_json::Value> {
    let (mut parts, mut deep, mut from) = (Vec::new(), 0, 0);
    for (i, c) in list.char_indices() {
        match c { '<' | '(' | '[' => deep += 1, '>' | ')' | ']' => deep -= 1, ',' if deep == 0 => { parts.push(&list[from..i]); from = i + 1; } _ => {} }
    }
    parts.push(&list[from..]);
    parts.into_iter().filter_map(|p| p.split_once(':')).filter(|(_, t)| !["State<", "AppHandle", "Window", "Request<", "Channel<"].iter().any(|own| t.contains(own))).map(|(n, t)| {
        let mut name = String::new();
        for (i, word) in n.trim().split('_').enumerate() {
            let mut letters = word.chars();
            if i == 0 { name.push_str(word); } else if let Some(c) = letters.next() { name.extend(c.to_uppercase()); name.push_str(letters.as_str()); }
        }
        serde_json::json!({ "name": name, "type": kind_of(t.trim()) })
    }).collect()
}

fn kind_of(t: &str) -> String {
    let inside = |outer: &str| t.strip_prefix(outer).and_then(|x| x.strip_suffix('>'));
    if let Some(x) = inside("Option<") { return format!("{}, or left out", kind_of(x.trim())); }
    if let Some(x) = inside("Vec<") { return format!("list of {}", kind_of(x.trim())); }
    match t {
        "String" => "text".into(),
        "bool" => "true or false".into(),
        "u8" | "u16" | "u32" | "u64" | "usize" | "i32" | "i64" | "f32" | "f64" => "number".into(),
        _ => t.rsplit("::").next().unwrap_or(t).into(),
    }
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
