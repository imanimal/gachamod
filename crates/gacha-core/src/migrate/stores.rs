//! Readers of migrate.rs for managers that keep mods, details or presets in a place of their own, each held against the
//! manager's code (docs/managers.md says which version): WZMM, GIMM, HoyoModManagerGo, uyujkk's Integrated Mod Manager,
//! d3dxSkinManage-Plus and FlairX. Hestia is hestia.rs. Owner: MODTOOLS area. Nothing here writes.

use super::readers::{clean, portable_homes};
use super::*;

/// The lines of an ini-like file, however it is saved.
fn lines_of(p: &Path) -> Vec<String> {
    if !fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() <= MAX_JSON) { return Vec::new(); }
    fs::read(p).map(|b| crate::ini::decode(&b).lines().map(|l| l.trim_start_matches('\u{feff}').to_string()).collect()).unwrap_or_default()
}

fn holds_ini(dir: &Path) -> bool { !files_with_ext(dir, "ini").is_empty() }

fn holds_ini_below(dir: &Path) -> bool { walkdir::WalkDir::new(dir).max_depth(8).into_iter().flatten().any(|e| e.file_type().is_file() && library::is_ini(&e.file_name().to_string_lossy())) }

/// `rel` below `root` as it is called now: turning a mod on or off gives its folder another name.
pub(super) fn called_now(root: &Path, rel: &str) -> Option<PathBuf> {
    let mut at = root.to_path_buf();
    for part in rel.split(['/', '\\']).filter(|p| !p.is_empty()) {
        if !is_folder_name(part) { return None; }
        let same = at.join(part);
        at = if same.exists() { same } else {
            let want = library::display_folder(part).to_lowercase();
            fs::read_dir(&at).ok()?.flatten().find(|e| library::display_folder(&e.file_name().to_string_lossy()).to_lowercase() == want)?.path()
        };
    }
    Some(at)
}

/// The first of a manager's words for a character that is one here, or its first word.
fn character_of(m: &crate::aliases::Matcher, words: &[Option<String>]) -> Option<String> {
    let words: Vec<&String> = words.iter().flatten().filter(|w| !w.trim().is_empty()).collect();
    words.iter().find_map(|w| m.exact(w)).or_else(|| words.iter().find_map(|w| m.best(&[w]))).or_else(|| words.first().map(|w| w.to_string()))
}

// ── WZMM ──

/// Folders WZMM never takes for a look of a mod.
const NO_LOOK: &[&str] = &["textures", "texture", "buffers", "buffer", "shaders", "shader", "meshes", "mesh", "uiresources", "uiresource", "ui", "__macosx"];

/// WZMM (ZZZ): `%APPDATA%\wzmm\settings.json` `xxmiPath` (the ZZMI folder). A mod is a folder in `Mods`, and in `dismods` when
/// it is off. `modmeta.json` there knows every mod by its folder's name in small letters ({name, character, author, sourceUrl,
/// id, description, nsfw}), `dowlinks.json` its page; the folder has a copy, which a renamed mod's is out of date in. Groups
/// `groups\<id>.json` {name, mods: [folder names], updatedAt}. `modvars\<mod>\<version>` keeps each file of a mod it has
/// downloaded, and the folder in Mods is a copy of the one that `.active_var` names.
pub(super) fn wzmm(env: &Env) -> Vec<Source> {
    if env.game != "zzz" { return Vec::new(); }
    let Some(dir) = env.roaming.as_ref().map(|r| r.join("wzmm")).filter(|d| d.is_dir()) else { return Vec::new() };
    let cfg = read_json(&dir.join("settings.json")).unwrap_or_default();
    let zzmi = text(&cfg, &["xxmiPath"]).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\XXMI\\ZZMI"));
    let mut s = Source::new("wzmm", "WZMM", &["WZMM.exe"], &dir);
    settings::wzmm(&mut s, &cfg);
    if same_dir(&zzmi.join("Mods"), &env.mods) {
        let off = zzmi.join("dismods");
        if off.is_dir() { s.outside = outside_at(&off, 1, &env.game); s.library = Some(off.clone()); }
        s.outside.extend(wzmm_versions(&zzmi.join("modvars"), &[&env.mods, &off]));
        let small = |f: &str| -> HashMap<String, Value> {
            read_json(&dir.join(f)).and_then(|v| v.as_object().cloned()).into_iter().flatten().map(|(k, v)| (k.trim().to_lowercase(), v)).collect()
        };
        let (known, pages) = (small("modmeta.json"), small("dowlinks.json"));
        for d in real_subdirs(&env.mods).into_iter().chain(real_subdirs(&off)) {
            let key = name_of(&d).trim().to_lowercase();
            let v = known.get(&key).cloned().unwrap_or_default();
            let gb_id = gb_id_in(text(&v, &["sourceUrl"]).as_deref()).or_else(|| gb_id_in(pages.get(&key).and_then(Value::as_str))).or_else(|| text(&v, &["id"])?.parse().ok());
            let meta = Meta {
                name: clean(text(&v, &["name"])), author: clean(text(&v, &["author"])), notes: clean(text(&v, &["description"])), gb_id,
                character: clean(text(&v, &["character"])).filter(|c| c != "Other"), nsfw: get(&v, "nsfw") == Some(&Value::Bool(true)), ..Default::default()
            };
            if meta != Meta::default() { s.meta.push((vec![Ref::Path(d)], meta)); }
        }
    }
    let mut groups: Vec<(i64, Preset)> = Vec::new();
    for f in files_with_ext(&dir.join("groups"), "json") {
        let Some(v) = read_json(&f) else { continue };
        // every folder in Mods is one mod to it, a character's too
        let refs = |n: String| match is_folder_name(&n) { true => vec![Ref::Name(n.clone()), Ref::Path(env.mods.join(n))], false => vec![Ref::Name(n)] };
        let entries = strings(get(&v, "mods")).into_iter().map(|n| Entry { refs: refs(n), ..Default::default() }).collect();
        groups.push((get(&v, "updatedAt").and_then(Value::as_i64).unwrap_or(0), Preset { name: text(&v, &["name"]).unwrap_or_else(|| stem(&f)), entries, ..Default::default() }));
    }
    // it lists the one changed last first
    groups.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    s.presets = groups.into_iter().map(|(_, p)| p).collect();
    vec![s]
}

/// The versions WZMM keeps that aren't the one in Mods or dismods (`places`): "<mod> (<version>)", off. A version with looks in
/// folders of their own comes whole when only some of them are in Mods.
fn wzmm_versions(kept: &Path, places: &[&Path]) -> Vec<Outside> {
    let mut out = Vec::new();
    for m in real_subdirs(kept) {
        let name = name_of(&m);
        let live = places.iter().map(|p| p.join(&name)).find(|p| p.is_dir());
        let said = lines_of(&m.join(".active_var")).join("\n").trim().to_string();
        let v: Value = serde_json::from_str(&said).ok().filter(Value::is_object).unwrap_or_default();
        // {version, subVariations, includeRoot}, or the version's name alone, or "version/look"
        let (active, looks, root) = if v.is_object() {
            (text(&v, &["version"]), Some(strings(get(&v, "subVariations"))), get(&v, "includeRoot") != Some(&Value::Bool(false)))
        } else if let Some((version, look)) = said.split_once('/') { (Some(version.to_string()), Some(vec![look.to_string()]), true) } else { (Some(said).filter(|x| !x.is_empty()), None, true) };
        let versions: Vec<PathBuf> = real_subdirs(&m).into_iter().filter(|d| holds_ini_below(d)).collect();
        let mut had = same::Here::new(&[]);
        if versions.len() > 1 { had.add(&live.iter().cloned().collect::<Vec<_>>()); }
        for (i, d) in versions.iter().enumerate() {
            let version = name_of(d);
            let chosen = active.as_ref().map_or(i == 0, |a| a.eq_ignore_ascii_case(&version));
            let there = |looks: &Vec<String>| (root || !holds_ini(d)) && real_subdirs(d).iter().filter(|l| !NO_LOOK.contains(&name_of(l).to_lowercase().as_str()) && holds_ini_below(l)).all(|l| looks.contains(&name_of(l)));
            if live.is_some() && chosen && looks.as_ref().is_none_or(there) { continue; }
            // its "Original" is a copy of the first one downloaded
            if versions.len() > 1 { if had.twin(d).is_some() { continue; } had.add(std::slice::from_ref(d)); }
            // without either folder it makes one of the first version, turned off
            let rel = if version == name || (live.is_none() && i == 0) { name.clone() } else { format!("{name} ({version})") };
            out.push(Outside { dir: d.clone(), rel, ..Default::default() });
        }
    }
    out
}

// ── GIMM ──

/// GIMM (Genshin): electron-store `%APPDATA%\gimm\config.json`, `modFolder` (its collection) and `gimiFolder` (Mods). A mod whose
/// inis are in a folder of its own is that folder to it: what it writes (`GIMM.jsonc`) is in there, and turning it on copies
/// that folder into Mods under its own name.
pub(super) fn gimm(env: &Env) -> Vec<Source> {
    let Some(cfg) = env.roaming.as_ref().map(|r| r.join("gimm").join("config.json")) else { return Vec::new() };
    let Some(v) = read_json(&cfg) else { return Vec::new() };
    if !text(&v, &["gimiFolder"]).is_some_and(|g| same_dir(Path::new(&g), &env.mods)) { return Vec::new(); }
    let mut s = Source::new("gimm", "GIMM", &["GIMM.exe"], &cfg);
    if let Some(lib) = text(&v, &["modFolder"]).map(PathBuf::from).filter(|p| p.is_dir()) {
        for d in real_subdirs(&lib) {
            let own = if holds_ini(&d) { d.clone() } else { real_subdirs(&d).into_iter().find(|x| holds_ini(x)).unwrap_or_else(|| d.clone()) };
            let copy = env.mods.join(name_of(&own));
            let shown = copy.is_dir().then_some(copy);
            if own != d {
                let names: Vec<String> = fs::read_dir(&own).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
                let f = crate::managers::own(&own, &names);
                if f.managers.contains(&"GIMM") { s.meta.push((vec![Ref::Path(d.clone())], Meta { name: f.name, author: f.author, character: f.character, version: f.version, ..Default::default() })); }
            }
            s.outside.push(Outside { rel: name_of(&d), on: shown.is_some(), shown, dir: d, ..Default::default() });
        }
        s.library = Some(lib);
    }
    vec![s]
}

// ── HoyoModManagerGo ──

/// What HoyoModManagerGo keeps beside a mod in its folder.
const HOYO_OWN: &[&str] = &["keymaps", "textures", "config"];

/// HoyoModManagerGo: SQLite `%LOCALAPPDATA%\HoyoModManagerGo\cache\hmm.db` (mod, tag, playlist, playlist_mod_cross_ref). Its
/// store is `<root>\<Genshin|StarRail|ZZZ|WuWa>\<character>\<fname>\`, where the first thing that isn't its own is the mod: a
/// zip, since it saves space unless told not to, or a folder. The root is `mods` beside the database until the player moves it
/// (`root_mod_dir` in its settings). Mods that are on are unpacked to `<Mods>\<id>_<fname>`.
pub(super) fn hoyomm(env: &Env) -> Vec<Source> {
    let (folder, number) = match env.game.as_str() { "gi" => ("Genshin", 1), "hsr" => ("StarRail", 2), "zzz" => ("ZZZ", 3), "ww" => ("WuWa", 4), _ => return Vec::new() };
    let Some(cache) = env.local.as_ref().map(|l| l.join("HoyoModManagerGo").join("cache")) else { return Vec::new() };
    let db = cache.join("hmm.db");
    let Some(c) = open_ro(&db) else { return Vec::new() };
    let root = rosedb_text(&cache.join("rosedb_basic"), "root_mod_dir").filter(|r| !r.trim().is_empty()).map_or_else(|| cache.join("mods"), PathBuf::from);
    let store = root.join(folder);
    if !store.is_dir() { return Vec::new(); }
    let mut s = Source::new("hoyomm", "HoyoModManagerGo", &["HoyoModManager.exe", "skin-mod-manager.exe"], &db);
    let mut tags: HashMap<i64, Vec<String>> = HashMap::new();
    if let Ok(mut st) = c.prepare("SELECT mod_id, tag_name FROM tag ORDER BY mod_id, tag_name") {
        for (id, t) in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))).into_iter().flatten().flatten() { if !t.trim().is_empty() { tags.entry(id).or_default().push(t); } }
    }
    if let Ok(mut st) = c.prepare("SELECT id, fname, char_name, gb_id, mod_link, selected FROM mod WHERE game = ?1") {
        type Row = (i64, String, String, Option<i64>, Option<String>, bool);
        let rows: Vec<Row> = st.query_map([number], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?))).into_iter().flatten().flatten().collect();
        for (id, fname, ch, gb, link, selected) in rows {
            if !is_folder_name(&fname) || !is_folder_name(&ch) { continue; }
            let kept = store.join(&ch).join(&fname);
            let mut inside: Vec<PathBuf> = fs::read_dir(&kept).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| !HOYO_OWN.contains(&name_of(p).as_str()) && name_of(p) != crate::model::SIDECAR_FILE).collect();
            inside.sort();
            let Some(dir) = inside.into_iter().next() else { continue };
            let copy = env.mods.join(format!("{id}_{fname}"));
            let shown = copy.is_dir().then_some(copy);
            s.ids.insert(id.to_string(), dir.clone());
            // the copies in Mods are named "<id>_<folder>": the folder name is the mod's
            s.meta.push((vec![Ref::Id(id.to_string())], Meta {
                name: Some(fname.clone()), character: Some(ch.clone()).filter(|c| !c.is_empty()), tags: tags.remove(&id).unwrap_or_default(),
                gb_id: gb.filter(|&g| g > 0).map(|g| g as u64).or_else(|| gb_id_in(link.as_deref())), ..Default::default()
            }));
            // picked, but not made into a copy in Mods yet
            let on = shown.is_some() || selected;
            s.outside.push(Outside { rel: if ch.is_empty() { fname } else { format!("{ch}/{fname}") }, on, shown, dir, ..Default::default() });
        }
    }
    if let Ok(mut st) = c.prepare("SELECT p.playlist_name, x.mod_id FROM playlist p JOIN playlist_mod_cross_ref x ON x.playlist_id = p.id WHERE p.game = ?1 ORDER BY p.id") {
        let rows = st.query_map([number], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)));
        let rows: Vec<(String, i64)> = rows.into_iter().flatten().flatten().filter(|(_, m)| s.ids.contains_key(&m.to_string())).collect();
        add_rows(&mut s.presets, rows.into_iter().map(|(p, m)| (p, vec![Ref::Id(m.to_string())])));
    }
    s.library = Some(store);
    vec![s]
}

/// The text a rosedb folder has for `key`: the last one written, unless it was deleted since.
fn rosedb_text(dir: &Path, key: &str) -> Option<String> {
    let mut found = None;
    for f in files_with_ext(dir, "seg") {
        if fs::metadata(&f).map(|m| m.len()).unwrap_or(0) > 64 * 1024 * 1024 { continue; }
        for r in wal_records(&fs::read(&f).unwrap_or_default()) {
            let Some((deleted, k, v)) = rosedb_record(&r) else { continue };
            if k == key.as_bytes() { found = if deleted { None } else { String::from_utf8(v.to_vec()).ok() }; }
        }
    }
    found
}

/// The records of a write-ahead log file: blocks of 32 KB with chunks of a 7-byte head (checksum, length, kind) and data. A
/// record is one chunk, or a first, middle and last one; what doesn't fit a head at the end of a block is filled up.
fn wal_records(b: &[u8]) -> Vec<Vec<u8>> {
    const BLOCK: usize = 32 * 1024;
    const HEAD: usize = 7;
    let (mut at, mut part, mut out) = (0, Vec::new(), Vec::new());
    while at + HEAD <= b.len() {
        let left = BLOCK - at % BLOCK;
        if left <= HEAD { at += left; continue; }
        let len = u16::from_le_bytes([b[at + 4], b[at + 5]]) as usize;
        let Some(data) = b.get(at + HEAD..at + HEAD + len) else { break };
        match b[at + 6] {
            0 => { if len > 0 { out.push(data.to_vec()); } }
            1 => part = data.to_vec(),
            2 => part.extend_from_slice(data),
            3 => { part.extend_from_slice(data); out.push(std::mem::take(&mut part)); }
            _ => break,
        }
        at += HEAD + len;
    }
    out
}

/// (deleted, key, value) of one rosedb record: its type, then batch, key length, value length and expiry as varints.
fn rosedb_record(r: &[u8]) -> Option<(bool, &[u8], &[u8])> {
    let mut at = 1;
    let mut varint = || -> Option<u64> {
        let mut n = 0u64;
        for shift in (0..64).step_by(7) {
            let b = *r.get(at)?;
            at += 1;
            n |= u64::from(b & 0x7f) << shift;
            if b & 0x80 == 0 { return Some(n); }
        }
        None
    };
    // the lengths are signed there: every other number is a negative one
    let size = |n: u64| usize::try_from(n >> 1).ok().filter(|_| n & 1 == 0);
    varint()?;
    let (k, v) = (size(varint()?)?, size(varint()?)?);
    varint()?;
    let key = r.get(at..at.checked_add(k)?)?;
    Some((r[0] == 1, key, r.get(at + k..(at + k).checked_add(v)?)?)).filter(|_| r[0] < 2)
}

// ── uyujkk's Integrated Mod Manager ──

/// A line's fields in its `config.ini`: "key=" and Base64 texts with tabs between them.
fn fields(line: &str, key: &str) -> Option<Vec<String>> {
    use base64::Engine;
    let word = |w: &str| base64::engine::general_purpose::STANDARD.decode(w.trim()).ok().and_then(|b| String::from_utf8(b).ok()).unwrap_or_default();
    Some(line.strip_prefix(key)?.strip_prefix('=')?.split('\t').map(word).collect())
}

/// uyujkk's Integrated Mod Manager keeps its files beside its program (`WinUI3\`): `beta-shell.json` with a repository for each
/// game (`SourcePath` holds `<character>\<mod>`, `TargetPath` is Mods), and `config.ini` with each mod's page. A mod that is on
/// is a link in Mods or a copy (`CopyDeployments` names its own), both called like the mod's folder. Combinations
/// (`ConfigurationProfiles`) are presets of a whole repository, outfits (`CharacterOutfits`) of one character; tags and picked
/// pictures are in `LocalLibraries`. Older versions have one repository, in `config.ini`. Its SQLite file is a cache.
pub(super) fn uyujkk(env: &Env) -> Vec<Source> {
    let at = |p: &Path| ["WinUI3", ""].iter().map(|d| p.join(d)).find(|d| d.join("beta-shell.json").is_file() || lines_of(&d.join("config.ini")).iter().any(|l| l.starts_with("source_dir=")));
    let mut homes: Vec<PathBuf> = env.local.iter().map(|l| l.join("Programs").join("Integrated Mod Manager")).filter(|p| at(p).is_some()).collect();
    homes.extend(portable_homes(env, &|p| at(p).is_some()));
    // (a test never asks this PC's own list)
    if !cfg!(test) || crate::sandbox::on() { homes.extend(games::uninstall_folders("Integrated Mod Manager", "{f4d32b77").into_iter().filter(|p| crate::sandbox::allows(p) && at(p).is_some())); }
    let m = crate::aliases::Matcher::new(&env.game, &[]);
    for home in homes.iter().filter_map(|h| at(h)) {
        let shell = read_json(&home.join("beta-shell.json")).unwrap_or_default();
        let lines = lines_of(&home.join("config.ini"));
        let one = |k: &str| lines.iter().find_map(|l| fields(l, k)?.into_iter().next()).filter(|x| !x.trim().is_empty());
        let mut repos: Vec<Value> = get(&shell, "Repositories").and_then(Value::as_array).cloned().unwrap_or_default();
        if repos.is_empty() { if let (Some(from), Some(to)) = (one("source_dir"), one("target_dir")) { repos.push(serde_json::json!({ "Id": "", "SourcePath": from, "TargetPath": to })); } }
        repos.retain(|r| text(r, &["TargetPath"]).is_some_and(|t| same_dir(Path::new(&t), &env.mods)) && text(r, &["SourcePath"]).is_some_and(|f| Path::new(&f).is_dir()));
        if repos.is_empty() { continue; }
        // both by the mod's folder
        let mut pages: HashMap<String, (Option<String>, Option<u64>)> = HashMap::new();
        for l in &lines {
            if let Some([p, link]) = fields(l, "mod_link").as_deref() { pages.entry(pkey(Path::new(p))).or_default().0 = clean(Some(link.clone())); }
            if let Some([p, site, item, _, page, ..]) = fields(l, "mod_origin").as_deref() {
                pages.entry(pkey(Path::new(p))).or_default().1 = gb_id_in(Some(page)).or_else(|| item.parse().ok().filter(|n| *n > 0 && site.eq_ignore_ascii_case("GameBanana")));
            }
        }
        let list = |k: &str| get(&shell, k).and_then(Value::as_array).cloned().unwrap_or_default();
        let mut s = Source::new("uyujkk", "Integrated Mod Manager (uyujkk)", &["ModFolderCopier.WinUI.exe", "IntegratedModManager.exe"], &home);
        settings::scheme(&mut s, text(&shell, &["ThemePreference"]), "system");
        for repo in &repos {
            let (id, from) = (text(repo, &["Id"]).unwrap_or_default(), PathBuf::from(text(repo, &["SourcePath"]).unwrap_or_default()));
            let mine = |v: &&Value| text(v, &["RepositoryId"]).unwrap_or_default() == id;
            // a folder in Mods called like the mod is its copy only when it is on the list
            let copies: Vec<String> = list("CopyDeployments").iter().filter(mine).filter(|c| text(c, &["Origin"]).as_deref() != Some("review"))
                .filter_map(|c| text(c, &["SourceRelativePath"])).map(|r| norm_rel(&r)).collect();
            let own = get(&shell, "LocalLibraries").and_then(Value::as_object).into_iter().flatten().find(|(k, _)| serde_json::from_str::<Vec<String>>(k).is_ok_and(|k| k.first() == Some(&id))).map(|(_, v)| v.clone()).unwrap_or_default();
            let by_rel = |k: &str| -> HashMap<String, Value> { get(&own, k).and_then(Value::as_object).into_iter().flatten().map(|(r, v)| (norm_rel(r), v.clone())).collect() };
            let (tags, pictures) = (by_rel("ModTags"), by_rel("ModPreviewFiles"));
            let stars: Vec<String> = list("OverlayFavoriteMods").iter().filter(mine).filter_map(|f| text(f, &["RelativePath"])).map(|r| norm_rel(&r)).collect();
            let called = get(repo, "CharacterAvatarBindings").and_then(Value::as_object).cloned().unwrap_or_default();
            for mut o in outside_at(&from, 2, &env.game) {
                let key = norm_rel(&o.rel);
                let copy = env.mods.join(name_of(&o.dir));
                if is_real_dir(&copy) && copies.contains(&key) { o.shown = Some(copy); o.on = true; }
                let (link, item) = pages.get(&pkey(&o.dir)).cloned().unwrap_or_default();
                let gb_id = gb_id_in(link.as_deref()).or(item);
                // the character is the folder above; one it doesn't know can be given a face of a known one
                let top = o.rel.split('/').next().filter(|_| o.rel.contains('/')).map(str::to_string);
                let face = top.as_ref().and_then(|t| called.iter().find(|(k, _)| k.eq_ignore_ascii_case(t))).and_then(|(_, v)| v.as_str()).map(str::to_string);
                let meta = Meta {
                    // another site's page has no place of its own here
                    notes: link.filter(|l| gb_id.is_none() && l.starts_with("http")).map(|l| format!("Link: {l}")), gb_id,
                    tags: strings(tags.get(&key)), favorite: stars.contains(&key), character: character_of(&m, &[face, top]), ..Default::default()
                };
                s.meta.push((vec![Ref::Path(o.dir.clone())], meta));
                if let Some(p) = pictures.get(&key).and_then(Value::as_str).filter(|p| is_folder_name(p)) { s.pictures.push((vec![Ref::Path(o.dir.clone())], o.dir.join(p))); }
                s.outside.push(o);
            }
            for slot in newest_slots(&list("ModPersistentSlots"), &id) { s.values.push((vec![Ref::Path(from.join(&slot.0))], slot.1)); }
            for p in list("ConfigurationProfiles").iter().chain(&list("CharacterOutfits")).filter(mine) {
                let Some(name) = text(p, &["Name"]) else { continue };
                let states = get(p, "PersistentStates").and_then(Value::as_array).cloned().unwrap_or_default();
                let mut entries: Vec<Entry> = strings(get(p, "ModRelativePaths")).into_iter().filter(|r| !r.split(['/', '\\']).any(|x| x == "..")).map(|r| {
                    let values = states.iter().find(|x| text(x, &["ModRelativePath"]).is_some_and(|x| norm_rel(&x) == norm_rel(&r))).map(slot_values).unwrap_or_default();
                    Entry { refs: vec![Ref::Path(from.join(&r))], values, ..Default::default() }
                }).collect();
                // an outfit leaves everybody else's mods as they are
                if let Some(ch) = text(p, &["Character"]) {
                    let theirs: Vec<String> = real_subdirs(&from.join(&ch)).iter().map(|d| name_of(d).to_lowercase()).collect();
                    entries.extend(library::mod_dirs(&env.mods).into_iter().filter(|(d, rel)| !off_rel(rel) && !library::only_off_inis(d) && !rel.split('/').any(|x| theirs.contains(&x.to_lowercase())))
                        .map(|(d, _)| Entry { refs: vec![Ref::Path(d)], ..Default::default() }));
                    s.presets.push(Preset { name: format!("{ch}: {name}"), entries, ..Default::default() });
                    continue;
                }
                s.presets.push(Preset { name, entries, ..Default::default() });
            }
            if s.library.is_none() { s.library = Some(from); }
        }
        return vec![s];
    }
    Vec::new()
}

/// A saved state's values: {RelativeIniPath: "mod.ini", Variable: "$swapvar", Value: "1"}.
fn slot_values(v: &Value) -> Vec<VarValue> {
    get(v, "Values").and_then(Value::as_array).into_iter().flatten().filter_map(|x| {
        let var = text(x, &["Variable"])?.trim_start_matches('$').to_string();
        Some(VarValue { ini: text(x, &["RelativeIniPath"])?.replace('\\', "/"), var, value: text(x, &["Value"])? }).filter(|v| !v.var.is_empty())
    }).collect()
}

/// Of each mod's saved states the one it shows as current: the one put on last.
fn newest_slots(slots: &[Value], repo: &str) -> Vec<(String, Vec<VarValue>)> {
    let mut best: HashMap<String, (String, String, Vec<VarValue>)> = HashMap::new();
    for v in slots.iter().filter(|v| text(v, &["RepositoryId"]).unwrap_or_default() == repo) {
        let (Some(rel), Some(at)) = (text(v, &["ModRelativePath"]), text(v, &["ActivatedAtUtc"])) else { continue };
        let vals = slot_values(v);
        if vals.is_empty() || rel.split(['/', '\\']).any(|x| x == "..") || best.get(&norm_rel(&rel)).is_some_and(|b| b.0 >= at) { continue; }
        best.insert(norm_rel(&rel), (at, rel, vals));
    }
    best.into_values().map(|(_, rel, vals)| (rel, vals)).collect()
}

// ── d3dxSkinManage-Plus ──

/// d3dxSkinManage-Plus, beside its program or in `%LOCALAPPDATA%\d3dxSkinManage-Plus`: `config\games.json` ({games: [{id, mods_path,
/// resource_dir}]}, a path in its folder without the front), `data\mod_index.db` and `data\presets.json`. Every mod is a
/// container `data\<resource_dir>\mods\<category>\...\<folder>` with the packed mod or a folder (`mods.path`), its pictures and
/// `.d3dxmeta\ini_overrides`, the inis the player changed. One that is on or was is unpacked in Mods with a `.d3dxmod` in it that
/// only has its id: name, page, character and picture are in the database. A preset's `character_mods` lists ids by category,
/// `mod_variants` the saved option values (`.d3dxmeta\variants\<id>.json`) each has on.
pub(super) fn d3dxplus(env: &Env) -> Vec<Source> {
    let marker = |p: &Path| p.join("data").join("mod_index.db").is_file() && p.join("config").join("games.json").is_file();
    let mut homes: Vec<PathBuf> = env.local.iter().map(|l| l.join("d3dxSkinManage-Plus")).filter(|p| marker(p)).collect();
    homes.extend(portable_homes(env, &marker));
    let m = crate::aliases::Matcher::new(&env.game, &[]);
    for home in homes {
        let games = read_json(&home.join("config").join("games.json")).and_then(|v| get(&v, "games").and_then(Value::as_array).cloned()).unwrap_or_default();
        let Some(game) = games.iter().find(|g| text(g, &["mods_path"]).is_some_and(|p| same_dir(&home.join(p), &env.mods))) else { continue };
        let (Some(id), Some(own)) = (text(game, &["id"]), text(game, &["resource_dir"])) else { continue };
        let data = home.join("data");
        let store = data.join(own);
        let Some(c) = open_ro(&data.join("mod_index.db")) else { continue };
        let mut s = Source::new("d3dxplus", "d3dxSkinManage-Plus", &["d3dxSkinManage-Plus.exe"], &home);
        // id -> (the one above, folder, name, English name, a character?)
        type Node = (Option<String>, String, String, String, bool);
        let mut nodes: HashMap<String, Node> = HashMap::new();
        if let Ok(mut st) = c.prepare("SELECT id, parent_id, directory_name, name, name_en, node_type FROM nodes WHERE game_id = ?1") {
            let rows = st.query_map([&id], |r| Ok((r.get::<_, String>(0)?, (r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get::<_, String>(5)? == "character"))));
            nodes.extend(rows.into_iter().flatten().flatten());
        }
        // what it unpacked in Mods, by the mod's id
        let here: HashMap<String, PathBuf> = real_subdirs(&env.mods).into_iter().filter_map(|d| {
            let v = read_json(&d.join(".d3dxmod")).filter(|v| text(v, &["kind"]).as_deref() == Some("d3dxSkinManage-Plus.deployment"))?;
            Some((text(&v, &["mod_id"])?, d))
        }).collect();
        type Row = (String, Option<String>, String, String, String, String, String);
        let rows: Vec<Row> = c.prepare("SELECT mod_id, node_id, name, folder_name, path, info_json, preview_images_json FROM mods WHERE game_id = ?1 ORDER BY imported_at")
            .and_then(|mut st| { let all: Vec<Row> = st.query_map([&id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))?.flatten().collect(); Ok(all) }).unwrap_or_default();
        let mut boxes: HashMap<String, PathBuf> = HashMap::new();
        for (mod_id, node, name, folder, body, info, previews) in rows {
            let (mut chain, mut up, mut whose) = (Vec::new(), node, Vec::new());
            while let Some(n) = up.as_ref().and_then(|n| nodes.get(n)).filter(|_| chain.len() < 32) {
                chain.push(n.1.clone());
                if n.4 && whose.is_empty() { whose = vec![clean(Some(n.3.clone())), clean(Some(n.2.clone()))]; }
                up = n.0.clone();
            }
            chain.reverse();
            if !chain.iter().chain([&folder]).all(|p| is_folder_name(p)) || body.split(['/', '\\']).any(|p| !is_folder_name(p)) { continue; }
            let above = chain.iter().fold(store.join("mods"), |d, p| d.join(p));
            let container = above.join(&folder);
            let dir = container.join(&body);
            let shown = here.get(&mod_id).cloned();
            if shown.is_none() && !dir.exists() { continue; }
            let info: Value = serde_json::from_str(&info).unwrap_or_default();
            let gb = info.pointer("/custom_data/gamebanana").cloned().unwrap_or_default();
            let rating = text(&info, &["age_rating"]).unwrap_or_default().to_uppercase();
            let meta = Meta {
                name: clean(Some(name)).or_else(|| Some(folder.clone())), author: clean(text(&info, &["author"])).or_else(|| clean(text(&gb, &["submitter_name"]))),
                notes: clean(text(&info, &["description"])), version: clean(text(&info, &["version"])).or_else(|| clean(text(&gb, &["version"]))), tags: strings(get(&info, "tags")),
                gb_id: text(&gb, &["mod_id"]).and_then(|n| n.parse().ok()).filter(|n| *n > 0).or_else(|| gb_id_in(text(&info, &["url"]).as_deref())),
                nsfw: rating == "R" || rating == "X", character: character_of(&m, &whose), ..Default::default()
            };
            let preview = serde_json::from_str::<Vec<Value>>(&previews).unwrap_or_default().iter().find_map(|r| {
                let base = match text(r, &["scope"])?.as_str() { "container" => container.clone(), "node" => above.clone(), "preview_cache" => store.join("preview_cache").join(&mod_id), _ => return None };
                let path = text(r, &["path"]).filter(|p| p.split(['/', '\\']).all(is_folder_name))?;
                Some(base.join(path)).filter(|p| p.is_file())
            });
            s.ids.insert(mod_id.to_lowercase(), dir.clone());
            boxes.insert(mod_id.clone(), container.clone());
            s.meta.push((vec![Ref::Id(mod_id)], meta));
            if let (Some(_), Some(p)) = (&shown, &preview) { s.pictures.push((vec![Ref::Path(dir.clone())], p.clone())); }
            let rel = chain.iter().chain([&folder]).cloned().collect::<Vec<_>>().join("/");
            let over = Some(container.join(".d3dxmeta").join("ini_overrides")).filter(|p| p.is_dir());
            let on = shown.as_ref().is_some_and(|d| !library::is_disabled_name(&name_of(d)));
            s.outside.push(Outside { dir, rel, on, shown, preview, over, ..Default::default() });
        }
        for p in read_json(&data.join("presets.json")).and_then(|v| get(&v, "presets").and_then(Value::as_array).cloned()).unwrap_or_default() {
            if text(&p, &["game_id"]).as_ref() != Some(&id) { continue; }
            let Some(name) = text(&p, &["name"]) else { continue };
            let looks = get(&p, "mod_variants").cloned().unwrap_or_default();
            let entries: Vec<Entry> = get(&p, "character_mods").and_then(Value::as_object).into_iter().flatten().flat_map(|(_, l)| strings(Some(l))).map(|mod_id| {
                let values = text(&looks, &[&mod_id]).filter(|v| is_folder_name(v)).zip(boxes.get(&mod_id)).map(|(v, b)| variant_values(&b.join(".d3dxmeta").join("variants").join(format!("{v}.json")))).unwrap_or_default();
                Entry { refs: vec![Ref::Id(mod_id)], values, ..Default::default() }
            }).collect();
            // every game has one to start with
            let first = get(&p, "is_default") == Some(&Value::Bool(true));
            if first && entries.is_empty() { continue; }
            s.presets.push(Preset { name: if first && name == "默认" { "Default".into() } else { name }, entries, about: clean(text(&p, &["description"])), ..Default::default() });
        }
        s.library = Some(store.join("mods"));
        return vec![s];
    }
    Vec::new()
}

/// The option values of a saved look: {variables: [{ini_path: "mod.ini", variable: "swapvar", value: "1"}]}.
fn variant_values(file: &Path) -> Vec<VarValue> {
    read_json(file).and_then(|v| get(&v, "variables").and_then(Value::as_array).cloned()).into_iter().flatten()
        .filter_map(|x| Some(VarValue { ini: text(&x, &["ini_path"])?.replace('\\', "/"), var: text(&x, &["variable"])?, value: text(&x, &["value"])? })).collect()
}

// ── FlairX ──

/// FlairX Mod Manager, portable (`app\` in its folder): `Settings\Settings.json` `GameXXMIRootPaths` {<importer>: an XXMI folder}, else
/// its own copy in `XXMI\`. Mods are `<XXMI>\<importer>\Mods\<category>\<mod>`, DISABLED_ when off, details in each one's
/// `mod.json`. Presets `Settings\Presets\<GI|HI|SR|WW|ZZ|EF>\<name>.json` ({<mod's folder name>: on}) leave the categories in
/// `ShuffleExcludedCategories` alone; `Settings\Favorites.json` `FavoriteMods` {<importer>: [folder names]}.
pub(super) fn flairx(env: &Env) -> Vec<Source> {
    let Some(tag) = games::def(&env.game).filter(|g| g.xxmi).map(|g| g.importer) else { return Vec::new() };
    let Some(short) = Some(tag).and_then(|t| Some(match t { "GIMI" => "GI", "HIMI" => "HI", "SRMI" => "SR", "WWMI" => "WW", "ZZMI" => "ZZ", "EFMI" => "EF", _ => return None })) else { return Vec::new() };
    let at = |p: &Path| [p.join("app"), p.to_path_buf()].into_iter().find(|d| read_json(&d.join("Settings").join("Settings.json")).is_some_and(|v| get(&v, "GameXXMIRootPaths").is_some()));
    for home in portable_homes(env, &|p| at(p).is_some()).iter().filter_map(|p| at(p)) {
        let own = home.join("Settings");
        let cfg = read_json(&own.join("Settings.json")).unwrap_or_default();
        let told = get(&cfg, "GameXXMIRootPaths").and_then(|r| text(r, &[tag])).map(|r| home.join(r)).filter(|r| r.is_dir());
        let loader = told.unwrap_or_else(|| home.join("XXMI")).join(tag);
        let mods = loader.join("Mods");
        if !mods.is_dir() { continue; }
        let mut s = Source::new("flairx", "FlairX Mod Manager", &["FlairX Mod Manager.exe"], &home);
        if same_dir(&mods, &env.mods) {
            s.inside = library::mod_dirs(&env.mods).len() as u32;
        } else {
            s.outside = outside_at(&mods, 2, &env.game);
            for o in &mut s.outside { o.on = !off_rel(&o.rel); }
            let lines = crate::ini::read_user_vars(&loader).unwrap_or_default();
            s.values = s.outside.iter().map(|o| (vec![Ref::Path(o.dir.clone())], crate::ini::user_vars_in(&lines, &loader, &o.rel))).filter(|(_, v)| !v.is_empty()).collect();
            s.library = Some(mods.clone());
        }
        let alone: Vec<String> = strings(get(&cfg, "ShuffleExcludedCategories").and_then(|c| get(c, tag))).iter().map(|c| c.to_lowercase()).collect();
        let kept: Vec<PathBuf> = if alone.is_empty() { Vec::new() } else {
            library::mod_dirs(&mods).into_iter().filter(|(_, rel)| !off_rel(rel) && rel.split('/').next().is_some_and(|t| alone.contains(&t.to_lowercase()))).map(|(d, _)| d).collect()
        };
        for f in files_with_ext(&own.join("Presets").join(short), "json") {
            let Some(Value::Object(list)) = read_json(&f) else { continue };
            let on = list.into_iter().filter(|(_, on)| on == &Value::Bool(true)).map(|(n, _)| Ref::Name(n));
            s.presets.push(Preset { name: stem(&f), entries: on.chain(kept.iter().cloned().map(Ref::Path)).map(|r| Entry { refs: vec![r], ..Default::default() }).collect(), ..Default::default() });
        }
        for n in strings(read_json(&own.join("Favorites.json")).and_then(|v| get(get(&v, "FavoriteMods")?, tag).cloned()).as_ref()) { s.meta.push((vec![Ref::Name(n)], Meta { favorite: true, ..Default::default() })); }
        return vec![s];
    }
    Vec::new()
}
