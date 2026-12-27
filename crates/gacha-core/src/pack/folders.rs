//! A pack that works without gachamod: the picked mods as a .zip or a plain folder, `<character folder>/<mod>/files`, sorted and
//! named the way one mod manager sorts them, or after the characters for anybody else. And the way back: an unpacked file with folders
//! by character, gachamod's or another manager's, is as many mods as it has mod folders (`apart`, which install.rs asks).
//!
//! What a manager calls its folders is a fixed table (data/folders/<id>.json), read from that manager's public code by
//! work/build/tools/folder-names.py and looked over by hand. A name is never guessed here: without an entry the folder keeps
//! gachamod's name, and the window marks it.

#[cfg(test)]
mod tests;

use super::*;
use crate::aliases::{norm, Matcher};
use crate::error::IoAt;
use crate::install::{sanitize_name, Candidate};
use std::sync::OnceLock;

/// How a manager sorts the mods in its folder.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Manager {
    #[serde(skip)]
    id: &'static str,
    name: String,
    /// The folder its character folders are in.
    top: String,
    /// What a character's folder starts with.
    group: String,
    /// Where a mod for nobody goes, from the top of its mods.
    none: String,
    /// Every folder is one mod, so there are none for characters.
    flat: bool,
    /// It takes a folder of any name for a character.
    any: bool,
    /// It has GameBanana's names, like gachamod.
    gamebanana: bool,
    /// It shows only mods with a `.pak`.
    paks: bool,
    games: Vec<String>,
    /// By game, gachamod's name for a character and the manager's folder.
    names: HashMap<String, HashMap<String, String>>,
}

const DATA: [(&str, &str); 10] = [
    ("jasm", include_str!("../../data/folders/jasm.json")),
    ("gmm", include_str!("../../data/folders/gmm.json")),
    ("imm", include_str!("../../data/folders/imm.json")),
    ("moddeck", include_str!("../../data/folders/moddeck.json")),
    ("xxmm", include_str!("../../data/folders/xxmm.json")),
    ("eous", include_str!("../../data/folders/eous.json")),
    ("fairy", include_str!("../../data/folders/fairy.json")),
    ("peaky", include_str!("../../data/folders/peaky.json")),
    ("aurora", include_str!("../../data/folders/aurora.json")),
    ("silverium", include_str!("../../data/folders/silverium.json")),
];

fn managers() -> &'static [Manager] {
    static ALL: OnceLock<Vec<Manager>> = OnceLock::new();
    ALL.get_or_init(|| DATA.iter().map(|(id, text)| Manager { id, ..serde_json::from_str(text).expect("data/folders reads (tested)") }).collect())
}

impl Manager {
    fn has(&self, game: &str) -> bool { self.games.iter().any(|g| g == game) || self.names.contains_key(game) }
}

/// Where mods for nobody go when it isn't for one manager: gachamod's own folder for them.
const NOBODY: &str = "Other";

/// The characters of a game, to know one under any of its names.
struct Roster { chars: Matcher, on_gamebanana: HashSet<String> }

impl Roster {
    fn of(db: &Db, game: &str) -> Result<Roster> {
        Ok(Roster {
            chars: library::matcher(db, game)?,
            on_gamebanana: library::characters(db, game)?.into_iter().filter(|c| c.gb_category_id.is_some()).map(|c| norm(&c.name)).collect(),
        })
    }
}

/// The folder a character's mods go in, and whether that is what the manager calls it for sure.
fn folder_of(to: Option<&Manager>, game: &str, character: Option<&str>, roster: &Roster) -> (String, bool) {
    let who = character.map(str::trim).filter(|c| !c.is_empty());
    let Some(m) = to else { return (who.map_or_else(|| NOBODY.into(), sanitize_name), true) };
    if m.flat { return (String::new(), true); }
    let Some(who) = who else { return (m.none.clone(), true) };
    let theirs = m.names.get(game).and_then(|t| {
        let find = |n: &str| t.iter().find(|(ours, _)| norm(ours) == norm(n)).map(|(_, f)| f.clone());
        find(who).or_else(|| find(&roster.chars.exact(who)?))
    });
    let own = sanitize_name(who);
    let sure = theirs.is_some() || m.any || (m.gamebanana && own == who && roster.on_gamebanana.contains(&norm(who)));
    let name = format!("{}{}", m.group, theirs.unwrap_or(own));
    (if m.top.is_empty() { name } else { format!("{}/{name}", m.top) }, sure)
}

/// A mod's place in the pack.
struct Spot<'a> { m: &'a ModEntry, folder: String, path: String, sure: bool }

/// A mod that doesn't go in, and why: "goes" (its files belong somewhere else than Mods, and gachamod puts them there), "code" (a
/// program for the game, which this manager doesn't show).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LeftOut { pub name: String, pub why: String }

fn spots<'a>(to: Option<&Manager>, game: &str, mods: &'a [ModEntry], roster: &Roster) -> (Vec<Spot<'a>>, Vec<LeftOut>) {
    let mut taken: HashSet<String> = HashSet::new();
    let (mut out, mut left) = (Vec::new(), Vec::new());
    for m in mods {
        let why = if m.goes.is_some() { "goes" } else if m.code_only && to.is_some_and(|t| t.paks) { "code" } else { "" };
        if !why.is_empty() { left.push(LeftOut { name: m.name.clone(), why: why.into() }); continue; }
        let (folder, sure) = folder_of(to, game, m.character.as_deref(), roster);
        // a name the loader or a manager would read as off isn't one
        let name = sanitize_name(library::display_folder(m.name.trim()));
        let at = |n: &str| if folder.is_empty() { n.to_string() } else { format!("{folder}/{n}") };
        let path = std::iter::once(at(&name)).chain((2..).map(|i| at(&format!("{name} ({i})")))).find(|p| taken.insert(p.to_lowercase())).unwrap_or_default();
        out.push(Spot { m, folder, path, sure });
    }
    (out, left)
}

/// A character folder of the pack, for the window.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FolderRow {
    pub character: Option<String>,
    /// From the top of the pack. Empty: the mods lie there themselves.
    pub folder: String,
    /// The manager has a folder of this name for the character. False: not found in its list, so the name is gachamod's.
    pub sure: bool,
    pub mods: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ManagerName { pub id: String, pub name: String }

/// What a pack in folders would look like.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FolderPlan {
    /// The managers there is a table for, of this game.
    pub managers: Vec<ManagerName>,
    pub rows: Vec<FolderRow>,
    pub mods: u32,
    pub size: u64,
    pub left: Vec<LeftOut>,
}

/// The one game's mods a request picks, and the manager it is for.
fn asked(db: &Db, req: &ExportRequest) -> Result<(Picked, String, Roster)> {
    let (scope, parts) = pick(db, req, false)?;
    let (mut parts, _) = narrow(req, &scope, parts);
    leave_out(req, &mut parts);
    let title = req.title.clone().filter(|t| !t.trim().is_empty()).unwrap_or_else(|| default_title(&scope, &parts));
    if parts.len() > 1 { return Err(Error::Invalid("A ZIP or a folder holds the mods of one game. Share each game by itself, or pick a .gmod file for all of them".into())); }
    let part = parts.pop().filter(|p| !p.mods.is_empty()).ok_or_else(|| Error::Invalid("There are no mods to export. Pick at least one".into()))?;
    let roster = Roster::of(db, &part.game)?;
    Ok((part, title, roster))
}

fn manager(id: &str) -> Result<Option<&'static Manager>> {
    if id.is_empty() { return Ok(None); }
    managers().iter().find(|m| m.id == id).map(Some).ok_or_else(|| Error::Invalid(format!("gachamod doesn't know the folder names of \"{id}\"")))
}

/// The folders a pack would have, before it is written.
pub fn plan_folders(db: &Db, req: &ExportRequest) -> Result<FolderPlan> {
    let to = manager(&req.to)?;
    let (part, _, roster) = asked(db, req)?;
    let (spots, left) = spots(to, &part.game, &part.mods, &roster);
    let mut plan = FolderPlan {
        managers: managers().iter().filter(|m| m.has(&part.game)).map(|m| ManagerName { id: m.id.into(), name: m.name.clone() }).collect(),
        mods: spots.len() as u32, size: spots.iter().map(|s| s.m.size_bytes).sum(), left, ..Default::default()
    };
    for s in spots {
        let name = s.path.rsplit('/').next().unwrap_or_default().to_string();
        match plan.rows.iter_mut().find(|r| r.folder == s.folder && r.character == s.m.character) {
            Some(r) => r.mods.push(name),
            None => plan.rows.push(FolderRow { character: s.m.character.clone(), folder: s.folder, sure: s.sure, mods: vec![name] }),
        }
    }
    plan.rows.sort_by_key(|r| (r.character.is_none(), r.folder.to_lowercase()));
    Ok(plan)
}

// ── writing ──

/// A mod's files the way its author made them: none of gachamod's own, and the author's picture back where the player put another.
fn authors_files(dir: &Path) -> Vec<(PathBuf, String, u64)> {
    let sc = library::read_sidecar(dir).unwrap_or_default();
    let is = |name: &str, rel: &str| name.eq_ignore_ascii_case(rel);
    let mut there: HashSet<String> = HashSet::new();
    mod_files(dir).into_iter().filter(|(_, rel, _)| {
        !rel.split('/').any(|p| p.to_ascii_lowercase().starts_with(".gachamod")) && !sc.custom_preview.as_deref().is_some_and(|p| is(p.trim(), rel))
    }).map(|(abs, rel, size)| {
        let kept = rel.to_ascii_lowercase().starts_with("preview-original") && sc.preview_backups.iter().any(|b| is(b.trim(), &rel));
        let rel = if kept { format!("preview.{}", ext_of(&rel)) } else { rel };
        (abs, rel, size)
    }).filter(|(_, rel, _)| there.insert(rel.to_lowercase())).collect()
}

fn line(s: &str) -> String { s.split_whitespace().collect::<Vec<_>>().join(" ") }

/// The text at the top of the pack: whose mods they are. In English for every reader, and `credits` reads it back.
fn credits_text(title: &str, game: &str, to: Option<&Manager>, spots: &[Spot]) -> String {
    let n = spots.len();
    let mut s = format!("{}\n{n} {} for {}, packed with gachamod. They belong to the people who made them.\n\n", line(title), if n == 1 { "mod" } else { "mods" }, game_name(game));
    s += &match to {
        Some(m) => format!("The folders are for {0}. Unpack them where {0} keeps the mods.\n", m.name),
        None => "The folders are named after the characters. Unpack them into your Mods folder, or give them to your mod manager.\n".into(),
    };
    for p in spots {
        s += &format!("\nFolder: {}\nMod: {}\n", p.path, line(&p.m.name));
        if let Some(c) = p.m.character.as_deref().map(line).filter(|c| !c.is_empty()) { s += &format!("Character: {c}\n"); }
        let from = p.m.source.as_ref();
        s += &format!("Author: {}\n", from.and_then(|f| f.submitter.as_deref()).map(line).filter(|a| !a.is_empty()).unwrap_or_else(|| "not known".into()));
        s += &format!("Page: {}\n", from.filter(|f| f.mod_id > 0).map(|f| gb_page(f.mod_id)).unwrap_or_else(|| "not known".into()));
    }
    s.replace('\n', "\r\n")
}

/// Give the finished pack its name. A file or folder that has it already stays, and this one gets " (2)".
fn into_place(part: &Path, dest: &Path, ext: &str) -> Result<PathBuf> {
    let name = dest.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let stem = name.strip_suffix(ext).unwrap_or(&name);
    for i in 1..1000 {
        let to = if i == 1 { dest.to_path_buf() } else { dest.with_file_name(format!("{stem} ({i}){ext}")) };
        if fs::symlink_metadata(&to).is_ok() { continue; }
        // an antivirus that looks into the new files holds them for a moment
        for wait in [150, 400, 1000, 0] {
            match crate::platform::rename_new(part, &to) {
                Ok(()) => return Ok(to),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => break,
                Err(e) if wait > 0 && matches!(e.raw_os_error(), Some(5 | 32)) => std::thread::sleep(Duration::from_millis(wait)),
                Err(e) => return Err(e).at(&to),
            }
        }
    }
    Err(Error::Conflict(format!("\"{name}\" and every name like it is taken there. Pick another name")))
}

/// A folder in a game's Mods would load every mod in it a second time.
fn not_in_mods(db: &Db, parent: &Path) -> Result<()> {
    let Ok(here) = fs::canonicalize(parent) else { return Ok(()) };
    for g in crate::games::all() {
        let mods = crate::games::paths(db, g.id).ok().and_then(|p| p.mods_dir).and_then(|m| fs::canonicalize(m).ok());
        if mods.is_some_and(|m| here.starts_with(m)) { return Err(Error::Invalid(format!("That's in your Mods folder for {}, so the game would load these mods twice. Pick another place", g.name))); }
    }
    Ok(())
}

/// Write the picked mods as a .zip or a folder. `dest` is the file or folder to make: neither is ever written over.
pub(super) fn export(db: &Shared, req: &ExportRequest, progress: &dyn Fn(u64, u64)) -> Result<ExportResult> {
    let zipped = req.files() == "zip";
    let mut dest = PathBuf::from(req.dest.trim());
    if zipped && ext_of(req.dest.trim()) != "zip" { dest.as_mut_os_string().push(".zip"); }
    let parent = dest.parent().filter(|p| !p.as_os_str().is_empty()).ok_or_else(|| Error::Invalid("Pick where to save the file".into()))?;
    go();
    let cancelled = |e: Error| if stopped() { Error::Cancelled } else { e };
    let to = manager(&req.to)?;
    let (part, title, roster) = crate::progress::aside(0.0, 0.1, || {
        let d = lock(db);
        if !zipped { not_in_mods(&d, parent)?; }
        asked(&d, req)
    })?;
    let (spots, left) = spots(to, &part.game, &part.mods, &roster);
    if spots.is_empty() { return Err(Error::Invalid(format!("Only gachamod can put these files in place: {}. Share them as a .gmod file", crate::ini::oxford(&left.iter().map(|l| l.name.clone()).collect::<Vec<_>>(), 5)))); }
    let mut files: Vec<Vec<(PathBuf, String, u64)>> = Vec::new();
    crate::progress::aside(0.1, 0.2, || -> Result<()> { for (i, s) in spots.iter().enumerate() {
        crate::progress::step(i, spots.len());
        if stopped() { return Err(Error::Cancelled); }
        let dir = Path::new(&s.m.path);
        if !dir.is_dir() { return Err(Error::Invalid(format!("{}'s folder isn't there any more. Rescan, then try again", s.m.name))); }
        files.push(authors_files(dir));
    } Ok(()) })?;
    let total: u64 = files.iter().flatten().map(|f| f.2).sum();
    let about = (format!("{} (mods and authors).txt", sanitize_name(&title)), credits_text(&title, &part.game, to, &spots));
    fs::create_dir_all(parent).at(parent)?;
    crate::platform::ensure_room(&dest, total)?;
    let job = Job { spots: &spots, files: &files, about, total };
    let (path, size) = crate::progress::part(0.2, 1.0, || if zipped { job.zip(&dest, progress) } else { job.folder(&dest, progress) }).map_err(cancelled)?;
    Ok(ExportResult { path: path.to_string_lossy().into_owned(), size, mods: spots.len() as u32, inside: spots.len() as u32, ..Default::default() })
}

struct Job<'a> { spots: &'a [Spot<'a>], files: &'a [Vec<(PathBuf, String, u64)>], about: (String, String), total: u64 }

impl Job<'_> {
    /// Every file in turn, told as mods.
    fn each(&self, progress: &dyn Fn(u64, u64), mut put: impl FnMut(&Path, &str, u64, &mut Throttle) -> Result<()>) -> Result<()> {
        let mut t = Throttle::new(progress, self.total);
        for (s, files) in crate::progress::each(self.spots.iter().zip(self.files).collect::<Vec<_>>()) {
            t.one = (0, files.iter().map(|f| f.2).sum());
            for (abs, rel, size) in files {
                if stopped() { return Err(Error::Cancelled); }
                put(abs, &format!("{}/{rel}", s.path), *size, &mut t)?;
            }
        }
        t.finish();
        Ok(())
    }

    fn zip(&self, dest: &Path, progress: &dyn Fn(u64, u64)) -> Result<(PathBuf, u64)> {
        let (part, file) = new_part(dest)?;
        let done = (|| -> Result<PathBuf> {
            let mut z = zip::ZipWriter::new(BufWriter::with_capacity(1 << 20, file));
            z.start_file(self.about.0.as_str(), packed(&self.about.0, 0)).map_err(zip_error)?;
            z.write_all(self.about.1.as_bytes()).at(dest)?;
            self.each(progress, |abs, at, size, t| {
                z.start_file(at, packed(at, size)).map_err(zip_error)?;
                send(abs, at, size, &mut z, t)
            })?;
            z.finish().map_err(zip_error)?.flush().at(dest)?;
            into_place(&part, dest, ".zip")
        })();
        if done.is_err() { let _ = fs::remove_file(&part); }
        crate::leftovers::untrack(&part);
        let path = done?;
        let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        Ok((path, size))
    }

    fn folder(&self, dest: &Path, progress: &dyn Fn(u64, u64)) -> Result<(PathBuf, u64)> {
        // filled under another name, so a pack that is there is a whole one
        let mut part = dest.as_os_str().to_owned();
        part.push(format!(".{}.part", &library::new_id()[..8]));
        let part = PathBuf::from(part);
        fs::create_dir(&part).at(&part)?;
        let done = (|| -> Result<PathBuf> {
            fs::write(part.join(&self.about.0), &self.about.1).at(dest.join(&self.about.0))?;
            self.each(progress, |abs, at, size, t| {
                let to = part.join(at);
                if let Some(p) = to.parent() { fs::create_dir_all(p).at(p)?; }
                let mut out = fs::OpenOptions::new().write(true).create_new(true).open(&to).at(dest.join(at))?;
                send(abs, at, size, &mut out, t)
            })?;
            into_place(&part, dest, "")
        })();
        if done.is_err() { let _ = fs::remove_dir_all(&part); }
        Ok((done?, self.total))
    }
}

// ── and back ──

/// One mod of a pack in folders: the candidates (install.rs) it is made of, and what the pack says about it.
pub(crate) struct Apart { pub keys: Vec<String>, pub name: String, pub character: Option<String>, pub source: Option<ModSource> }

/// A mod as a pack's text names it.
#[derive(Debug, Default, PartialEq)]
struct Credit { folder: String, name: String, character: Option<String>, author: Option<String>, page: Option<u64> }

/// The text of `credits_text`, read back. Empty when it is some other text.
fn credits(text: &str) -> Vec<Credit> {
    let mut out: Vec<Credit> = Vec::new();
    for l in text.lines() {
        let Some((k, v)) = l.split_once(": ") else { continue };
        let v = v.trim();
        if k == "Folder" { out.push(Credit { folder: v.trim_matches('/').into(), ..Default::default() }); continue; }
        let Some(c) = out.last_mut().filter(|_| !v.is_empty()) else { continue };
        match k {
            "Mod" => c.name = v.chars().take(200).collect(),
            "Character" => c.character = Some(v.chars().take(80).collect()),
            "Author" if v != "not known" => c.author = Some(v.chars().take(200).collect()),
            "Page" => c.page = v.strip_prefix("https://gamebanana.com/mods/").and_then(|id| id.parse().ok()).filter(|&id| id > 0),
            _ => {}
        }
    }
    out.retain(|c| !c.folder.is_empty() && !c.name.is_empty());
    out
}

/// The pack's text in an unpacked file, at its top or in the one folder there, with that folder's path.
fn credits_in(staging: &Path) -> Option<(String, Vec<Credit>)> {
    let (mut dir, mut at) = (staging.to_path_buf(), String::new());
    for _ in 0..4 {
        let (mut dirs, mut texts) = (Vec::new(), Vec::new());
        for e in fs::read_dir(&dir).ok()?.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let Ok(m) = e.metadata() else { continue };
            if m.is_dir() { dirs.push(name) } else if ext_of(&name) == "txt" && m.len() < 8 << 20 { texts.push(e.path()) }
        }
        let found = texts.iter().filter_map(|p| fs::read(p).ok()).map(|b| credits(&crate::ini::decode(&b))).find(|c| !c.is_empty());
        if let Some(c) = found { return Some((at, c)); }
        let [one] = dirs.as_slice() else { return None };
        dir = dir.join(one);
        at = format!("{at}{one}/");
    }
    None
}

/// The mod folders of an unpacked pack with gachamod's text, those somebody added to it too. Empty when it isn't one.
pub(crate) fn mods_in(staging: &Path) -> Vec<PathBuf> {
    let Some((top, list)) = credits_in(staging) else { return Vec::new() };
    let mut out: Vec<PathBuf> = list.iter().filter_map(|c| crate::archive::safe_relative(&format!("{top}{}", c.folder))).map(|r| staging.join(r)).filter(|d| d.is_dir()).collect();
    let listed = out.len();
    if listed == 0 { return out; }
    for c in crate::install::find_roots(staging).unwrap_or_default() {
        let d = staging.join(&c.key);
        if !out[..listed].iter().any(|l| d.starts_with(l)) { out.push(d); }
    }
    out
}

/// Whose folder a name stands for, in gachamod's names or in one of the managers': the character, or none when it could be several,
/// or is a folder for mods of nobody. None: it is no such folder.
fn whose(game: &str, chars: &Matcher, folder: &str) -> Option<Option<String>> {
    let name = library::display_folder(folder).trim();
    let name = managers().iter().filter(|m| !m.group.is_empty()).find_map(|m| name.strip_prefix(m.group.as_str())).unwrap_or(name).trim();
    if let Some(c) = chars.exact(name) { return Some(Some(c)); }
    let n = norm(name);
    if n.is_empty() { return None; }
    if chars.group(name).is_some() || n == norm(NOBODY) || managers().iter().any(|m| m.none.rsplit('/').next().is_some_and(|l| norm(l) == n)) { return Some(None); }
    let mut who: Vec<&String> = managers().iter().filter_map(|m| m.names.get(game)).flatten().filter(|(_, theirs)| norm(theirs) == n).map(|(ours, _)| ours).collect();
    who.sort();
    who.dedup();
    match who.as_slice() {
        [one] => Some(chars.exact(one).or_else(|| Some(one.to_string()))),
        // "Jane Doe - Default Outfit", as Fairy's Secret Folder makes them
        [] => name.rsplit_once(" - ").and_then(|(c, _)| whose(game, chars, c)),
        _ => Some(None),
    }
}

/// The mods of an unpacked file that is a pack in folders, each with the character its folder is for. None when it isn't one: two
/// folders for one character can as well be the versions of one mod, so without gachamod's text it takes several mods for one
/// character beside those of another, or something only a manager leaves there.
pub(crate) fn apart(d: &Db, game: &str, staging: &Path, all: &[Candidate]) -> Option<Vec<Apart>> {
    let chars = library::matcher(d, game).ok()?;
    if let Some((top, list)) = credits_in(staging) {
        let mut left: Vec<&Candidate> = all.iter().collect();
        let mut out = Vec::new();
        for c in list {
            let at = format!("{top}{}", c.folder).to_lowercase();
            let (its, rest): (Vec<&Candidate>, Vec<&Candidate>) = left.into_iter().partition(|x| { let k = x.key.to_lowercase(); k == at || k.starts_with(&format!("{at}/")) });
            left = rest;
            if its.is_empty() { continue; }
            let source = c.page.map(|id| ModSource { site: "gamebanana".into(), mod_id: id, url: gb_page(id), submitter: c.author, ..Default::default() });
            let character = c.character.map(|w| chars.exact(&w).unwrap_or(w));
            out.push(Apart { keys: its.iter().map(|x| x.key.clone()).collect(), name: c.name, character, source });
        }
        if out.is_empty() { return None; }
        // what somebody added to it since
        out.extend(left.into_iter().map(|x| Apart { keys: vec![x.key.clone()], name: x.label.clone(), character: None, source: None }));
        return Some(out);
    }

    if all.len() < 2 { return None; }
    struct Group { path: String, keys: Vec<String>, name: String, who: Option<String>, folder: Option<String> }
    let mut groups: Vec<Group> = Vec::new();
    let mut from_a_manager = false;
    for c in all {
        let segs: Vec<&str> = c.key.split('/').collect();
        let at = (0..segs.len().saturating_sub(1)).find_map(|i| Some((i, whose(game, &chars, segs[i])?)));
        let g = match at {
            Some((i, who)) => {
                from_a_manager |= managers().iter().any(|m| (!m.group.is_empty() && segs[i].starts_with(m.group.as_str())) || (i > 0 && !m.top.is_empty() && segs[i - 1].eq_ignore_ascii_case(&m.top)));
                Group { path: segs[..=i + 1].join("/"), keys: vec![], name: library::display_folder(segs[i + 1]).to_string(), who, folder: Some(segs[..=i].join("/")) }
            }
            None => Group { path: c.key.clone(), keys: vec![], name: c.label.clone(), who: None, folder: None },
        };
        let k = groups.iter().position(|h| h.path == g.path).unwrap_or_else(|| { groups.push(g); groups.len() - 1 });
        groups[k].keys.push(c.key.clone());
    }
    let dir = |rel: &str| staging.join(rel);
    let placed = groups.iter().filter(|g| g.folder.is_some()).count();
    if groups.len() < 2 || placed * 2 < groups.len() { return None; }
    // the files a manager keeps in a mod's folder. Mods for games with .pak files bring a mod.json of their own
    let paks = crate::games::def(game).is_some_and(|g| g.paks());
    let theirs: Vec<Option<crate::managers::Foreign>> = groups.iter().map(|g| if paks { None } else { crate::managers::read(&dir(&g.path)) }).collect();
    from_a_manager |= theirs.iter().flatten().count() * 2 >= groups.len();
    if !from_a_manager {
        let folders: HashSet<&String> = groups.iter().filter_map(|g| g.folder.as_ref()).collect();
        let whom: HashSet<&String> = groups.iter().filter_map(|g| g.who.as_ref()).collect();
        // portraits and icons of everybody are one mod for the menus
        let models = groups.iter().filter(|g| g.keys.iter().any(|k| { let f = crate::ini::quick_facts(&dir(k)); f.paks || !f.draws.is_empty() })).count();
        if whom.len() < 2 || folders.len() == placed || models * 2 < groups.len() { return None; }
    }
    Some(groups.into_iter().zip(theirs).map(|(g, f)| {
        let mut sc = Sidecar { name: g.name.clone(), character: g.who, ..Default::default() };
        if let Some(f) = f { crate::managers::merge(&mut sc, &f, &chars, &g.name, false); }
        Apart { keys: g.keys, name: sc.name, character: sc.character, source: sc.source }
    }).collect())
}
