//! More readers for migrate.rs, one per manager: ModDeck, Eous Modify, Mod 管家, Nahida Desktop, d3dxSkinManage,
//! ACGCAG and the managers that park off mods in a folder beside Mods. Owner: MODTOOLS area (docs/spec.md, "Moving
//! from other managers"; docs/managers.md has what each manager keeps where). Each reads one manager's files for one
//! game and returns `Source`s; nothing here writes.

use super::*;

/// Folders a portable program may be in, holding `marker`: what the user picked (or a folder above it), the usual
/// places, and one level under them.
pub(super) fn portable_homes(env: &Env, marker: &dyn Fn(&Path) -> bool) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let mut look = |p: &Path| { if marker(p) && !out.iter().any(|x| same_dir(x, p)) { out.push(p.to_path_buf()); } };
    if let Some(p) = &env.picked {
        let p = if p.is_file() { p.parent().map(Path::to_path_buf).unwrap_or_default() } else { p.clone() };
        for a in p.ancestors().take(3) { look(a); }
    }
    for base in &env.search {
        look(base);
        for a in real_subdirs(base) { look(&a); }
    }
    out
}

pub(super) fn clean(x: Option<String>) -> Option<String> { x.map(|t| t.trim().to_string()).filter(|t| !t.is_empty()) }

// ── ModDeck ──

/// ModDeck: `%APPDATA%\ModDeck` (portable: `ModDeck-data` beside ModDeck.exe). `settings.json` `games.<id>.modsPath`, or for a game
/// it has two loaders for (from 4.0) `games.<id>.engineProfiles.xxmi.modsPath`; `characters.json` says who a folder is;
/// roster schemes in `presets\<id>\roster-presets.json` ({presets: [{name, assignments: {<character folder>:
/// {modName, presetId, mods: [{modName, presetId}]}}}]}; older versions: one `roster-presets.json` keyed by game id)
/// and per-mod variant presets `presets\<id>\<character folder>\<mod>.json` ([{id, name, variables}]). A scheme sets
/// the mods of the characters it names and leaves the others alone, so its profile keeps the mods on now elsewhere.
pub(super) fn moddeck(env: &Env) -> Vec<Source> {
    let mut dirs: Vec<PathBuf> = env.roaming.iter().map(|r| r.join("ModDeck")).collect();
    dirs.extend(portable_homes(env, &|p| p.join("ModDeck-data").join("settings.json").is_file()).into_iter().map(|p| p.join("ModDeck-data")));
    for dir in dirs {
        let Some(settings) = read_json(&dir.join("settings.json")) else { continue };
        let Some(gid) = get(&settings, "games").and_then(Value::as_object)
            .and_then(|g| g.iter().find(|(_, x)| [text(x, &["modsPath"]), get(x, "engineProfiles").and_then(|e| text(get(e, "xxmi")?, &["modsPath"]))].into_iter().flatten().any(|m| same_dir(Path::new(&m), &env.mods))))
            .map(|(k, _)| k.clone()) else { continue };
        let mut s = Source::new("moddeck", "ModDeck", &["ModDeck.exe", "moddeck.exe"], &dir);
        let mods = library::mod_dirs(&env.mods);
        s.inside = mods.len() as u32;
        settings::moddeck(&mut s, &dir, &settings, &gid);
        // a folder the player named freely and told ModDeck whose it is
        let people = read_json(&dir.join("characters.json")).and_then(|v| get(get(&v, "games")?, &gid)?.as_object().cloned()).unwrap_or_default();
        for (d, rel) in &mods {
            let top = library::display_folder(rel.split('/').next().unwrap_or_default());
            let whose = people.iter().find(|(k, _)| library::display_folder(k).eq_ignore_ascii_case(top)).and_then(|(_, c)| clean(text(c, &["canonicalEnName", "displayName"])));
            if whose.is_some() { s.meta.push((vec![Ref::Path(d.clone())], Meta { character: whose, ..Default::default() })); }
        }
        let here = dir.join("presets").join(&gid);
        let schemes: Vec<Value> = match read_json(&here.join("roster-presets.json")) {
            Some(v) => get(&v, "presets").and_then(Value::as_array).or_else(|| v.as_array()).cloned().unwrap_or_default(),
            None => read_json(&dir.join("roster-presets.json"))
                .and_then(|v| get(&v, "presets").and_then(|p| get(p, &gid)).and_then(Value::as_array).cloned()).unwrap_or_default(),
        };
        for p in &schemes {
            let (Some(name), Some(asg)) = (text(p, &["name"]), get(p, "assignments").and_then(Value::as_object)) else { continue };
            let mut entries = Vec::new();
            for (ch, a) in asg {
                let mut items: Vec<(String, Option<String>)> = get(a, "mods").and_then(Value::as_array)
                    .map(|l| l.iter().filter_map(|m| Some((text(m, &["modName"])?, text(m, &["presetId"])))).collect()).unwrap_or_default();
                if items.is_empty() { if let Some(m) = text(a, &["modName"]) { items.push((m, text(a, &["presetId"]))); } }
                for (m, pid) in items {
                    let leaf = library::display_folder(&m).to_string();
                    let values = pid.map(|id| moddeck_values(&here.join(ch).join(format!("{leaf}.json")), &id, ch, &leaf)).unwrap_or_default();
                    entries.push(Entry { refs: vec![Ref::Rel(format!("{ch}/{leaf}"))], values, ..Default::default() });
                }
            }
            let named: Vec<String> = asg.keys().map(|k| library::display_folder(k).to_lowercase()).collect();
            for (d, rel) in &mods {
                let top = rel.split(['/', '\\']).next().unwrap_or_default();
                if off_rel(rel) || library::only_off_inis(d) || named.contains(&library::display_folder(top).to_lowercase()) { continue; }
                entries.push(Entry { refs: vec![Ref::Path(d.clone())], ..Default::default() });
            }
            s.presets.push(Preset { name, entries, ..Default::default() });
        }
        return vec![s];
    }
    Vec::new()
}

/// One ModDeck variant preset's option values. Its keys are d3dx_user.ini's (`$\mods\<character>\<mod>\mod.ini\var`)
/// or short (`$\mod.ini\var`).
fn moddeck_values(file: &Path, id: &str, ch: &str, leaf: &str) -> Vec<VarValue> {
    let Some(Value::Array(list)) = read_json(file) else { return Vec::new() };
    let Some(vars) = list.iter().find(|p| text(p, &["id"]).as_deref() == Some(id)).and_then(|p| get(p, "variables")).and_then(Value::as_object) else { return Vec::new() };
    let long = format!("mods\\{ch}\\{leaf}\\").to_lowercase();
    let short: serde_json::Map<String, Value> = vars.iter().map(|(k, v)| {
        let k = k.trim().trim_start_matches('$').trim_start_matches(['\\', '/']).replace('/', "\\");
        let k = if k.to_lowercase().starts_with(&long) { k[long.len()..].to_string() } else { k };
        (k, v.clone())
    }).collect();
    values_from_pairs(Some(&Value::Object(short)))
}

// ── Eous Modify ──

/// Eous Modify (ZZZ, before that GMM for ZZZ): SQLite `%APPDATA%\com.eousmodify.modmanager\eous-modify.db`; `settings`
/// `mods_folder_path`, `mods` (`folder_name` = path from Mods without DISABLED_, name, author, agent_id, image_filename: a file
/// in the mod's folder, `mod_preview.<ext>` when the player picked it), `agents` (name, full_name) and `mod_groups` (a
/// group's name becomes a tag). Mods stay in Mods, off with DISABLED_.
pub(super) fn eous(env: &Env) -> Vec<Source> {
    let Some(db) = env.roaming.as_ref().map(|r| r.join("com.eousmodify.modmanager").join("eous-modify.db")) else { return Vec::new() };
    let Some(c) = open_ro(&db) else { return Vec::new() };
    let mods: Option<String> = c.query_row("SELECT value FROM settings WHERE key = 'mods_folder_path'", [], |r| r.get(0)).ok();
    if !mods.is_some_and(|m| same_dir(Path::new(&m), &env.mods)) { return Vec::new(); }
    let mut s = Source::new("eous", "Eous Modify", &["eous-modify.exe", "Eous Modify.exe"], &db);
    // full_name came in a later version
    let groups = "LEFT JOIN mod_group_members gm ON gm.mod_id = m.id LEFT JOIN mod_groups g ON g.id = gm.group_id ORDER BY m.id";
    let st = c.prepare(&format!("SELECT m.folder_name, m.name, m.author, COALESCE(a.full_name, a.name), g.name FROM mods m LEFT JOIN agents a ON a.id = m.agent_id {groups}"))
        .or_else(|_| c.prepare(&format!("SELECT m.folder_name, m.name, m.author, a.name, g.name FROM mods m LEFT JOIN agents a ON a.id = m.agent_id {groups}")));
    if let Ok(mut st) = st {
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, Option<String>>(3)?, r.get::<_, Option<String>>(4)?)));
        for (folder, name, author, agent, group) in rows.into_iter().flatten().flatten() {
            s.inside += 1;
            s.meta.push((vec![Ref::Rel(folder)], Meta { name: clean(name), author: clean(author), character: clean(agent), tags: clean(group).into_iter().collect(), ..Default::default() }));
        }
    }
    if let Ok(mut st) = c.prepare("SELECT folder_name, image_filename FROM mods WHERE image_filename LIKE 'mod_preview.%'") {
        for (folder, file) in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).into_iter().flatten().flatten().filter(|(_, f)| is_folder_name(f)) {
            if let Some(d) = stores::called_now(&env.mods, &folder) { s.pictures.push((vec![Ref::Rel(folder)], d.join(file))); }
        }
    }
    vec![s]
}

// ── Mod 管家 ──

/// A mod's id there: its path from Mods, with "#1" behind it for the second of two with one name (one on, one off).
pub(super) fn butler_refs(id: &str) -> Vec<Ref> {
    let mut refs = vec![Ref::Rel(id.to_string())];
    if let Some((plain, n)) = id.rsplit_once('#') { if !n.is_empty() && n.len() < 4 && n.chars().all(|c| c.is_ascii_digit()) { refs.push(Ref::Rel(plain.to_string())); } }
    refs
}

/// Mod 管家 (782838's XXMI Mod Manager; ZZZ, HSR, WuWa): `%USERPROFILE%\.mod-manager\config.json` (`.zzmi-manager` before
/// 1.5.72; {games: {zzmi|srmi|wwmi: {mods_dir, xxmi_root, libraries, libs_abs, char_overrides, pinned_mods}}}, older files
/// flat) and `presets.json` ({zzmi: {<name>: {enabled: [ids]}}}). A mod's id is its path from Mods without DISABLED. Its
/// repository (`libraries` from the XXMI folder, `libs_abs` anywhere) holds mods outside Mods, which don't load.
pub(super) fn butler(env: &Env) -> Vec<Source> {
    let Some(dir) = env.home.iter().flat_map(|h| [".mod-manager", ".zzmi-manager"].map(|d| h.join(d))).find(|d| d.is_dir()) else { return Vec::new() };
    let Some(cfg) = read_json(&dir.join("config.json")) else { return Vec::new() };
    let mut games: Vec<(String, Value)> = get(&cfg, "games").and_then(Value::as_object)
        .map(|o| o.iter().map(|(k, v)| (k.to_lowercase(), v.clone())).collect()).unwrap_or_default();
    games.push((text(&cfg, &["importer"]).unwrap_or_default().to_lowercase(), cfg.clone()));
    let Some((key, g)) = games.into_iter().find(|(_, g)| text(g, &["mods_dir"]).is_some_and(|m| same_dir(Path::new(&m), &env.mods))) else { return Vec::new() };
    let mut s = Source::new("butler", "Mod 管家", &["Mod-Manager.exe", "ZZMI-Mod-Manager.exe"], &dir.join("config.json"));
    s.inside = library::mod_dirs(&env.mods).len() as u32;
    settings::butler(&mut s, &cfg, &g, &env.mods);
    let root = text(&g, &["xxmi_root", "zzmi_root"]).map(PathBuf::from);
    let mut libs: Vec<PathBuf> = strings(get(&g, "libs_abs")).into_iter().map(PathBuf::from).collect();
    if let Some(r) = &root { libs.extend(strings(get(&g, "libraries")).into_iter().map(|l| r.join(l))); }
    for lib in libs.into_iter().filter(|l| l.is_dir() && !same_dir(l, &env.mods)) {
        s.outside.extend(outside_at(&lib, 2, &env.game));
        if s.library.is_none() { s.library = Some(lib); }
    }
    for (id, ch) in get(&g, "char_overrides").and_then(Value::as_object).into_iter().flatten() {
        if let Some(ch) = ch.as_str().map(str::trim).filter(|c| !c.is_empty()) {
            s.meta.push((butler_refs(id), Meta { character: Some(ch.into()), ..Default::default() }));
        }
    }
    for id in strings(get(&g, "pinned_mods")) { s.meta.push((butler_refs(&id), Meta { favorite: true, ..Default::default() })); }
    // in the file's order
    let all: HashMap<String, InOrder> = read_as(&dir.join("presets.json")).unwrap_or_default();
    if let Some((_, InOrder(list))) = all.iter().find(|(k, _)| k.to_lowercase() == key) {
        for (name, p) in list {
            s.presets.push(Preset { name: name.clone(), entries: strings(get(p, "enabled")).into_iter().map(|id| Entry { refs: butler_refs(&id), ..Default::default() }).collect(), ..Default::default() });
        }
    }
    vec![s]
}

// ── Nahida Desktop ──

/// Nahida Desktop: SQLite `%USERPROFILE%\.nahida-desktop\data.db`. `game_paths` (`modFolderPath`, its folder of mods,
/// and `linkedModFolderPath`, the importer's Mods when Nahida links them), presets in `mod_presets` and
/// `mod_preset_items` (`relative_path` from its folder, `is_enabled`). Off mods carry "DISABLED " or "DISABLED_".
pub(super) fn nahida(env: &Env) -> Vec<Source> {
    let Some(db) = env.home.as_ref().map(|h| h.join(".nahida-desktop").join("data.db")) else { return Vec::new() };
    let Some(c) = open_ro(&db) else { return Vec::new() };
    // its older databases know a game by its name only
    let Some(mut st) = ["id", "game"].iter().find_map(|id| c.prepare(&format!("SELECT {id}, game, modFolderPath, linkedModFolderPath FROM game_paths")).ok()) else { return Vec::new() };
    let rows: Vec<(String, String, String, Option<String>)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).into_iter().flatten().flatten().collect();
    let Some((id, game, folder, _)) = rows.into_iter()
        .find(|(_, _, f, l)| same_dir(Path::new(f), &env.mods) || l.as_deref().is_some_and(|l| same_dir(Path::new(l), &env.mods))) else { return Vec::new() };
    let folder = PathBuf::from(folder);
    let mut s = Source::new("nahida", "Nahida Desktop", &["nahida-desktop.exe", "Nahida Desktop.exe"], &db);
    if same_dir(&folder, &env.mods) {
        s.inside = library::mod_dirs(&env.mods).len() as u32;
    } else if folder.is_dir() {
        s.outside = library_mods(&folder).into_iter().map(|(dir, rel)| Outside { on: !off_rel(&rel), dir, rel, ..Default::default() }).collect();
        s.library = Some(folder.clone());
    }
    let q = "SELECT p.name, i.relative_path FROM mod_presets p JOIN mod_preset_items i ON i.preset_id = p.id \
             WHERE (p.game_id = ?1 OR p.game_id = ?2) AND i.is_enabled = 1 ORDER BY p.name, i.item_order";
    if let Ok(mut st) = c.prepare(q) {
        let rows = st.query_map(params![id, game], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)));
        // its own folder first: Mods can have another at the same path
        add_rows(&mut s.presets, rows.into_iter().flatten().flatten().map(|(p, rel)| (p, vec![Ref::Path(folder.join(&rel)), Ref::Rel(rel)])));
    }
    if let Ok(mut st) = c.prepare("SELECT name, description FROM mod_presets WHERE game_id = ?1 OR game_id = ?2") {
        for (name, about) in st.query_map(params![id, game], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))).into_iter().flatten().flatten() {
            if let Some(p) = s.presets.iter_mut().find(|p| p.name == name) { p.about = clean(about); }
        }
    }
    settings::nahida(&mut s, &c);
    vec![s]
}

// ── d3dxSkinManage ──

/// The user of d3dxSkinManage whose game is `game`: its `configuration` names the game folder or exe, or its own
/// 3DMigoto's d3dx.ini targets the exe.
fn d3dx_user_game(user: &Path, game: &games::GameDef) -> bool {
    let names: Vec<String> = game.exe_names.iter().chain(game.folder_names).map(|n| n.to_lowercase()).collect();
    let path = read_json(&user.join("configuration")).and_then(|c| text(&c, &["GamePath"])).unwrap_or_default().to_lowercase();
    if names.iter().any(|n| path.contains(n.as_str())) { return true; }
    let ini = fs::read(user.join("work").join("d3dx.ini")).map(|b| crate::ini::decode(&b).to_lowercase()).unwrap_or_default();
    ini.lines().filter(|l| l.trim_start().starts_with("target")).any(|l| game.exe_names.iter().any(|e| l.contains(&e.to_lowercase())))
}

/// d3dxSkinManage (numlinka), portable, the manager most of the Chinese community started with. Per user
/// `home\<user>\`: `modsIndex\*.json` ({mods: {<SHA>: {object (the character), name, author, explain, tags,
/// grading}}}), `configuration` (JSON, `GamePath`), and its own 3DMigoto in `work\`, whose `Mods\<SHA>` are the loaded
/// mods (`disabled-<SHA>` unloaded but kept). Every mod is also an archive `resources\mods\<SHA>`, pictures
/// `resources\preview\<SHA>.<ext>`. Mods come in as `<object>\<name>`: loaded ones on, the rest off (unpacked from the
/// archive when there's no folder). It leaves `Mods\_<name>` alone, where people put mods and shared tools by hand: the
/// game loads those too, so they come in on.
pub(super) fn d3dxsm(env: &Env) -> Vec<Source> {
    let Some(def) = games::def(&env.game) else { return Vec::new() };
    let marker = |p: &Path| p.join("home").is_dir() && p.join("resources").join("mods").is_dir();
    for root in portable_homes(env, &marker) {
        for user in real_subdirs(&root.join("home")) {
            if !user.join("modsIndex").is_dir() || !d3dx_user_game(&user, def) { continue; }
            let work = user.join("work").join("Mods");
            let inside = same_dir(&work, &env.mods);
            let mut s = Source::new("d3dxsm", "d3dxSkinManage", &["d3dxSkinManage.exe"], &root);
            let extracted: HashMap<String, PathBuf> = real_subdirs(&work).into_iter().map(|d| (name_of(&d).to_lowercase(), d)).collect();
            for f in files_with_ext(&user.join("modsIndex"), "json") {
                let Some(mods) = read_json(&f).and_then(|v| get(&v, "mods").and_then(Value::as_object).cloned()) else { continue };
                for (sha, item) in &mods {
                    let key = sha.to_lowercase();
                    let archive = root.join("resources").join("mods").join(sha);
                    let (dir, loaded) = match (extracted.get(&key), extracted.get(&format!("disabled-{key}"))) {
                        (Some(d), _) => (d.clone(), true),
                        (None, Some(d)) => (d.clone(), false),
                        (None, None) if archive.is_file() => (archive, false),
                        _ => continue,
                    };
                    let object = clean(text(item, &["object"]));
                    let name = clean(text(item, &["name"])).unwrap_or_else(|| sha.clone());
                    let rel = match &object { Some(o) => format!("{}/{}", crate::install::sanitize_name(o), crate::install::sanitize_name(&name)), None => crate::install::sanitize_name(&name) };
                    let preview = ["png", "jpg", "jpeg", "webp"].iter().map(|x| root.join("resources").join("preview").join(format!("{sha}.{x}"))).find(|p| p.is_file());
                    let grading = text(item, &["grading"]).unwrap_or_default().to_uppercase();
                    s.meta.push((vec![Ref::Path(dir.clone())], Meta {
                        name: Some(name), author: clean(text(item, &["author"])), notes: clean(text(item, &["explain"])), tags: strings(get(item, "tags")),
                        character: object, nsfw: grading == "R" || grading == "X", ..Default::default()
                    }));
                    let shown = (inside && dir.is_dir()).then(|| dir.clone());
                    s.outside.push(Outside { dir, rel, on: loaded, shown, preview, ..Default::default() });
                }
            }
            for d in extracted.values().filter(|d| name_of(d).starts_with('_')) {
                let rel = name_of(d).trim_start_matches('_').to_string();
                if !rel.is_empty() && (!files_with_ext(d, "ini").is_empty() || !library::mod_dirs(d).is_empty()) { s.outside.push(Outside { dir: d.clone(), rel, on: true, shown: inside.then(|| d.clone()), ..Default::default() }); }
            }
            if s.outside.is_empty() { continue; }
            s.library = Some(work);
            return vec![s];
        }
    }
    Vec::new()
}

// ── ACGCAG ──

/// ACGCAG (Genshin), portable: `acgcag_mods\<id>\<id>.json` ({itemid, mod_name, character, nsfw, file_name (the
/// archive beside it), local_preview_file}) and its own GIMI in `3dmigoto\`, where an installed mod is
/// `3dmigoto\Mods\<id>`. Installed mods come in on, the rest unpacked from their archives, off.
pub(super) fn acgcag(env: &Env) -> Vec<Source> {
    if env.game != "gi" { return Vec::new(); }
    let Some(home) = portable_homes(env, &|p| p.join("acgcag_mods").is_dir()).into_iter().next() else { return Vec::new() };
    let installed_in = home.join("3dmigoto").join("Mods");
    let inside = same_dir(&installed_in, &env.mods);
    let mut s = Source::new("acgcag", "ACGCAG", &["acgcag.exe", "ACGCAG.exe"], &home);
    for d in real_subdirs(&home.join("acgcag_mods")) {
        let id = name_of(&d);
        let Some(info) = read_json(&d.join(format!("{id}.json"))) else { continue };
        let name = clean(text(&info, &["mod_name"])).unwrap_or_else(|| id.clone());
        let installed = installed_in.join(&id);
        let archive = text(&info, &["file_name"]).map(|f| d.join(f)).filter(|p| p.is_file());
        let (dir, on) = if installed.is_dir() { (installed, true) } else if let Some(a) = archive { (a, false) } else { continue };
        let character = clean(text(&info, &["character"]));
        let rel = match &character { Some(c) => format!("{}/{}", crate::install::sanitize_name(c), crate::install::sanitize_name(&name)), None => crate::install::sanitize_name(&name) };
        let preview = text(&info, &["local_preview_file"]).map(|f| d.join(f));
        s.meta.push((vec![Ref::Path(dir.clone())], Meta {
            name: Some(name), character, gb_id: text(&info, &["itemid"]).and_then(|i| i.parse().ok()),
            nsfw: get(&info, "nsfw") == Some(&Value::Bool(true)), ..Default::default()
        }));
        let shown = (inside && on).then(|| dir.clone());
        s.outside.push(Outside { dir, rel, on, shown, preview, ..Default::default() });
    }
    s.library = Some(home.join("acgcag_mods"));
    vec![s]
}

// ── folders of off mods beside Mods ──

/// Managers that keep the mods that are off in a folder beside Mods, where 3DMigoto never loads them: (id, name, folder,
/// program).
const OFF_FOLDERS: &[(&str, &str, &str, &[&str])] = &[
    ("modswapper", "Simple ModSwapper", "disabledMods", &["mod_manager.exe"]),
    ("efmimm", "EFMI Mod Manager", "Disabled_Mods", &["EFMI_Mod_Manager_v2.0.exe"]),
    ("modmanager", "Modmanager", "Mods Disabled", &["modmanager.exe"]),
];

/// Simple ModSwapper (`disabledMods`, and `brokenMods` for the ones the player marked), EFMI Mod Manager (`Disabled_Mods`) and
/// Modmanager by Regalomalo (`Mods Disabled`, which has every mod: turning one on copies it into Mods). The first two keep files
/// beside their program, which can be anywhere: `mod_presets.json` and `modswapper.json` ({<folder>: {nsfw, sfw, favorite}}),
/// `mod_manager_config.json`.
pub(super) fn off_folders(env: &Env) -> Vec<Source> {
    let Some(parent) = env.mods.parent().filter(|p| !p.as_os_str().is_empty()) else { return Vec::new() };
    let here = real_subdirs(parent);
    let mut out = Vec::new();
    for (id, name, folder, exes) in OFF_FOLDERS {
        let dir = here.iter().find(|d| name_of(d).eq_ignore_ascii_case(folder));
        let mut s = Source::new(id, name, exes, dir.map_or(parent, |d| d));
        if let Some(dir) = dir { s.outside = outside_at(dir, 1, &env.game); s.library = Some(dir.clone()); }
        let homes = |file: &'static str| [parent.to_path_buf(), env.mods.clone()].into_iter().chain(portable_homes(env, &|p| p.join(file).is_file())).map(move |p| p.join(file)).filter(|p| p.is_file());
        match *id {
            "modswapper" => {
                if let Some(broken) = here.iter().find(|d| name_of(d).eq_ignore_ascii_case("brokenMods")).filter(|_| dir.is_some()) {
                    for o in outside_at(broken, 1, &env.game) {
                        s.meta.push((vec![Ref::Path(o.dir.clone())], Meta { tags: vec!["Broken".into()], ..Default::default() }));
                        s.outside.push(o);
                    }
                }
                let presets = homes("mod_presets.json").find_map(|f| Some((swapper_presets(&f, &env.mods)?, f)));
                // which Mods its marks are about isn't in there: the ones beside these presets, or in the loader's folder
                let marks = presets.as_ref().and_then(|(_, f)| f.parent().map(Path::to_path_buf)).into_iter().chain(dir.map(|_| parent.to_path_buf())).find_map(|d| read_json(&d.join("modswapper.json")));
                for (n, v) in marks.as_ref().and_then(Value::as_object).into_iter().flatten().filter(|(n, _)| is_folder_name(n)) {
                    let is = |k: &str| get(v, k) == Some(&Value::Bool(true));
                    if is("nsfw") || is("favorite") { s.meta.push((vec![Ref::Name(n.clone()), Ref::Path(env.mods.join(n))], Meta { nsfw: is("nsfw"), favorite: is("favorite"), ..Default::default() })); }
                }
                s.presets = presets.map(|p| p.0).unwrap_or_default();
            }
            "efmimm" => { if let Some((f, v)) = homes("mod_manager_config.json").find_map(|f| Some((f.clone(), read_json(&f).filter(|v| text(v, &["game_path"]).is_some_and(|g| same_dir(&Path::new(&g).join("Mods"), &env.mods)))?))) { s.place = f; efmimm(&mut s, &v, &env.mods, dir.map(PathBuf::as_path)); } }
            _ => for o in &mut s.outside { let copy = env.mods.join(name_of(&o.dir)); if is_real_dir(&copy) && !o.rel.contains('/') { o.shown = Some(copy); o.on = true; } }
        }
        if s.outside.is_empty() && s.presets.is_empty() && s.meta.is_empty() { continue; }
        out.push(s);
    }
    out
}

/// Simple ModSwapper's `mod_presets.json`: {<its Mods folder>: {<name>: {enabled: [folders], disabled: [folders]}}}.
fn swapper_presets(file: &Path, mods: &Path) -> Option<Vec<Preset>> {
    let all: HashMap<String, InOrder> = read_as(file)?;
    let mine = all.into_iter().find(|(m, _)| same_dir(Path::new(m), mods))?.1;
    Some(mine.0.into_iter().map(|(name, p)| {
        // every folder in Mods is one mod to it
        let refs = |n: String| match is_folder_name(&n) { true => vec![Ref::Name(n.clone()), Ref::Path(mods.join(n))], false => vec![Ref::Name(n)] };
        Preset { name, entries: strings(get(&p, "enabled")).into_iter().map(|n| Entry { refs: refs(n), ..Default::default() }).collect(), ..Default::default() }
    }).collect())
}

/// EFMI Mod Manager's `mod_manager_config.json`, by the names of the mods' folders: `mod_notes` (the name shown instead),
/// `mod_images` (a picture, from the mod's folder or anywhere) and `mod_groups` {<group>: [folders]}, which become tags.
fn efmimm(s: &mut Source, v: &Value, mods: &Path, off: Option<&Path>) {
    let mut known: std::collections::BTreeMap<String, Meta> = std::collections::BTreeMap::new();
    for (n, note) in get(v, "mod_notes").and_then(Value::as_object).into_iter().flatten() { known.entry(n.clone()).or_default().name = clean(note.as_str().map(str::to_string)); }
    for (g, l) in get(v, "mod_groups").and_then(Value::as_object).into_iter().flatten() { for n in strings(Some(l)) { known.entry(n).or_default().tags.push(g.clone()); } }
    let at = |n: &str| Some(n).filter(|n| is_folder_name(n)).and_then(|n| [Some(mods), off].into_iter().flatten().map(|d| d.join(n)).find(|d| d.is_dir()));
    for (n, m) in known { if let Some(d) = at(&n).filter(|_| m != Meta::default()) { s.meta.push((vec![Ref::Path(d), Ref::Name(n)], m)); } }
    for (n, p) in get(v, "mod_images").and_then(Value::as_object).into_iter().flatten() {
        let (Some(d), Some(p)) = (at(n), p.as_str()) else { continue };
        let own = !Path::new(p).is_absolute() && !p.contains(':') && !p.starts_with(['/', '\\']) && p.split(['/', '\\']).all(is_folder_name);
        let pic = if own { Some(d.join(p)) } else { settings::here(p) };
        if let Some(pic) = pic.filter(|p| p.is_file()) { s.pictures.push((vec![Ref::Path(d)], pic)); }
    }
}

// ── managers of .pak mods (Silver Palace, Neverness to Everness) ──

/// The game's project folder ("Silver Palace\SilverPalace"), which has its Content.
fn project(env: &Env) -> Option<PathBuf> {
    let g = crate::games::def(&env.game)?;
    env.search.iter().filter_map(|d| g.project_in(d)).find(|p| p.join("Content").is_dir())
}

fn lying(l: crate::paks::Lying) -> Outside { Outside { dir: l.at, rel: l.rel, on: l.on, ..Default::default() } }

/// What Aurora Launcher puts in front of the name of a group's folder.
const AURORA_GROUP: &str = "AU GRP - ";

/// Aurora Launcher: its mods sit in the game's `Content\Paks\AuroraMods`, in any folders. A mod that is off has
/// ".disabled" behind its .pak. A group is a folder there, "AU GRP - <name>": the mod comes into a folder of the name, and
/// the name is whose it is when it's a character's, else a tag. A mod's picture is its `icon.png`. Its modules are `.asi` files, off the same way,
/// in `%APPDATA%\Aurora\UserData\ThirdParty\<game>\Modules`, copied into the game's `Everlight\Modules` for a start.
pub(super) fn aurora(env: &Env) -> Vec<Source> {
    let Some(p) = project(env) else { return Vec::new() };
    let dir = p.join("Content").join("Paks").join(crate::paks::AURORA);
    let config = settings::aurora_config(env.roaming.as_deref(), &env.game);
    let own = env.roaming.as_ref().map(|r| r.join("Aurora").join("UserData").join("ThirdParty"));
    let modules: Vec<PathBuf> = own.iter().flat_map(|t| [t.join(&env.game).join("Modules"), t.join("Modules")]).chain([p.join("Binaries").join("Win64").join("Everlight").join("Modules")]).filter(|d| d.is_dir()).collect();
    // its Lua scripts lie beside its own program
    let scripts = crate::games::uninstall_folders("Aurora Launcher", "aurora").into_iter().find_map(|d| Some(d.join("Bin").join(&env.game).join("Lua").join("ue4ss").join("Mods")).filter(|d| d.is_dir()));
    let mut programs = crate::paks::code::lying_in(&modules);
    programs.extend(scripts.iter().flat_map(|d| crate::paks::code::scripts_in(d)));
    if !dir.is_dir() && config.is_none() && programs.is_empty() { return Vec::new(); }
    let mut s = Source::new("aurora", "Aurora Launcher", &["Aurora.exe"], if dir.is_dir() { &dir } else { config.as_ref().map(|c| &c.0).or(modules.first()).or(scripts.as_ref()).unwrap_or(&dir) });
    // gachamod's own are there too when Aurora is what loads them
    s.outside = crate::paks::by_hand_in(&env.library, &p, crate::paks::AURORA).into_iter().map(lying).collect();
    let m = crate::aliases::Matcher::new(&env.game, &[]);
    for o in &mut s.outside {
        // (with its own file in there, managers.rs finds the picture)
        o.preview = Some(o.dir.join("icon.png")).filter(|p| p.is_file() && !o.dir.join(".aurora-source.json").is_file());
        let Some(group) = o.rel.strip_prefix(AURORA_GROUP).and_then(|r| r.split_once('/')).map(|(g, _)| g.trim().to_string()).filter(|g| !g.is_empty()) else { continue };
        o.rel = o.rel[AURORA_GROUP.len()..].to_string();
        let whose = m.exact(&group);
        s.meta.push((vec![Ref::Path(o.dir.clone())], Meta { tags: whose.is_none().then(|| group.clone()).into_iter().collect(), character: whose, ..Default::default() }));
    }
    s.outside.extend(programs.into_iter().map(lying));
    settings::aurora(&mut s, env, &dir);
    s.library = Some(dir).filter(|d| d.is_dir());
    vec![s]
}

/// Silverium: `%APPDATA%\Silverium\config.json` `managedLibraryPath` (else its `Library`) with a folder per mod, each with
/// `.silverium-gb.json` {gbModId, gbVersion} for one from GameBanana. A mod that is on has a copy in the game's
/// `Binaries\Win64\SilveriumMods`.
pub(super) fn silverium(env: &Env) -> Vec<Source> {
    let Some(home) = env.roaming.as_ref().map(|r| r.join("Silverium")).filter(|d| d.is_dir()) else { return Vec::new() };
    let lib = read_json(&home.join("config.json")).and_then(|c| text(&c, &["managedLibraryPath"])).map(PathBuf::from).filter(|p| p.is_dir()).unwrap_or_else(|| home.join("Library"));
    let game = project(env).map(|p| p.join("Binaries").join("Win64").join("SilveriumMods"));
    let mut s = Source::new("silverium", "Silverium", &["Silverium.exe"], &home);
    for d in real_subdirs(&lib) {
        if !crate::paks::holds_set(&d) { continue; }
        let on = game.as_ref().is_some_and(|g| g.join(name_of(&d)).is_dir());
        if let Some(gb) = read_json(&d.join(".silverium-gb.json")).and_then(|v| text(&v, &["gbModId"])).and_then(|n| n.parse().ok()) {
            s.meta.push((vec![Ref::Path(d.clone())], Meta { gb_id: Some(gb), ..Default::default() }));
        }
        s.outside.push(Outside { rel: name_of(&d), dir: d, on, ..Default::default() });
    }
    s.library = Some(lib);
    settings::silverium(&mut s, &home);
    vec![s]
}

/// Silver Palace Mod Manager: portable, a `data` folder beside its exe with `mods.json` ({key: {name, modId, charName,
/// active}}) and the mods in `library\<key>`.
pub(super) fn spmm(env: &Env) -> Vec<Source> {
    let mut out = Vec::new();
    for home in portable_homes(env, &|p| p.join("data").join("mods.json").is_file() && p.join("data").join("library").is_dir()) {
        let data = home.join("data");
        let Some(Value::Object(mods)) = read_json(&data.join("mods.json")) else { continue };
        let mut s = Source::new("spmm", "Silver Palace Mod Manager", &["SilverPalaceModManager.exe"], &home);
        for (key, v) in &mods {
            // the key is a folder's name, never a way out of the library
            if key.contains(['/', '\\', ':']) || key.contains("..") { continue; }
            let dir = data.join("library").join(key);
            if !dir.is_dir() || !(crate::paks::holds_set(&dir) || crate::paks::code::may_be(&dir)) { continue; }
            let name = text(v, &["name"]).unwrap_or_else(|| key.clone());
            s.meta.push((vec![Ref::Path(dir.clone())], Meta {
                name: Some(name.clone()), gb_id: text(v, &["modId"]).and_then(|n| n.parse().ok()), author: text(v, &["author"]),
                character: text(v, &["charName"]), nsfw: get(v, "nsfw").and_then(Value::as_bool).unwrap_or(false), ..Default::default()
            }));
            s.outside.push(Outside { rel: crate::install::sanitize_name(&name), dir, on: get(v, "active").and_then(Value::as_bool).unwrap_or(false), ..Default::default() });
        }
        s.library = Some(data.join("library"));
        settings::spmm(&mut s, &data, &env.game);
        out.push(s);
    }
    out
}

/// Mods put into the game's folder by hand, or by a manager that keeps no list of its own: for Silver Palace the plugin
/// folder the game reads, and `~mods`, which it read until an update; for the others `~mods`, which their loaders read.
pub(super) fn by_hand(env: &Env) -> Vec<Source> {
    let Some(p) = project(env) else { return Vec::new() };
    // programs and scripts beside the exe
    let programs: Vec<Outside> = crate::paks::code::by_hand(&p).into_iter().map(lying).collect();
    if env.game != "sp" {
        let dir = p.join("Content").join("Paks").join("~mods");
        // where Hestia puts the ones it turns off
        let off = crate::paks::lying_in(&p.join("Content").join("~mods-disabledByHestia"));
        if !dir.is_dir() && programs.is_empty() && off.is_empty() { return Vec::new(); }
        let mut s = Source::new("byhand", "the game's folder", &[], if dir.is_dir() { &dir } else { &p });
        s.outside = crate::paks::by_hand_in(&env.library, &p, "~mods").into_iter().map(lying).chain(off.into_iter().map(|l| Outside { on: false, ..lying(l) })).chain(programs).collect();
        s.library = Some(dir).filter(|d| d.is_dir());
        return vec![s];
    }
    let old = p.join("Content").join("Paks").join("~mods");
    let mut s = Source::new("byhand", "the game's folder", &[], &p);
    s.outside = crate::paks::by_hand(&env.library, &p).into_iter().map(lying).collect();
    // the game doesn't load these any more
    s.outside.extend(crate::paks::lying_in(&old).into_iter().map(|l| Outside { on: false, ..lying(l) }));
    for o in &programs { if let Some(k) = crate::paks::code::settings::known_at(&o.dir) { s.meta.push((vec![Ref::Path(o.dir.clone())], Meta { gb_id: Some(k.page), author: Some(k.author.into()), ..Default::default() })); } }
    s.outside.extend(programs);
    vec![s]
}
