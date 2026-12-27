//! Mods another manager kept as one that an older gachamod took in part by part, "body" and "face" as two mods that
//! switch each other off. New ones come in whole (rule 5 of "Finding mods"); these stay as they are until the player says
//! yes to the offer on the Mods page. Then the folder they share becomes the mod where it is: nothing in it moves, so
//! saved options, keys and the other manager's own record stay right, and Undo makes each of them a mod again.

use super::*;
use crate::managers::SidecarBack;
use crate::model::{ModState, ModStates};
use std::collections::BTreeMap;

/// Mods that are the parts of one, and what putting them together makes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Split {
    /// The folder they share, from Mods. The key for `put_together` and `leave_split`.
    pub folder: String,
    pub name: String,
    pub character: Option<String>,
    /// The picture the whole will have: a file or a URL.
    pub preview: Option<String>,
    /// Its GameBanana mod and whether it's for adults, which say if the picture shows.
    pub page: Option<u64>,
    pub nsfw: bool,
    pub parts: Vec<SplitPart>,
    /// Icon packs in the folder. They go with whatever is worn, so they stay mods of their own.
    pub apart: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SplitPart {
    pub id: String,
    pub name: String,
    /// On now, as the player sees it.
    pub now: bool,
    /// On with the mod afterwards. Another look of a part before it isn't, and neither is one that was off by hand.
    pub on: bool,
}

/// What `put_together` did.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SplitsDone {
    /// The mods it made, by id.
    pub mods: Vec<String>,
    pub notes: Vec<String>,
    pub undo: Vec<SplitBack>,
}

/// The mods of one folder as they were, for Undo.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SplitBack {
    folder: String,
    lead: String,
    mods: Vec<SidecarBack>,
    states: Vec<ModState>,
    vars: Vec<(String, VarValue)>,
    profiles: Vec<(i64, String, bool)>,
    profile_vars: Vec<(i64, String, VarValue)>,
    /// Folders that went out of this one (from, to).
    moved: Vec<(String, String)>,
    /// The picture copied up to the folder.
    copied: Option<String>,
    /// Sub-mods that went to the lead.
    children: Vec<SidecarBack>,
}

struct Plan {
    split: Split,
    dir: PathBuf,
    /// The parts, the lead first: its id, details and place in in-game switching are the whole's.
    mods: Vec<ModEntry>,
    apart: Vec<String>,
    sc: Sidecar,
    picture: Option<PathBuf>,
}

fn left_key(game: &str) -> String { format!("{game}.splitsLeft") }
/// The folder as an answer is remembered: whether it is on doesn't matter.
fn clean(rel: &str) -> String { rel.split('/').map(|p| display_folder(p).to_lowercase()).collect::<Vec<_>>().join("/") }

/// The mods of a game that are split into parts and that the player hasn't answered about yet.
pub fn splits(db: &Db, game: &str) -> Result<Vec<Split>> {
    let left: HashSet<String> = db.setting_json(&left_key(game))?.unwrap_or_default();
    Ok(plans(db, game)?.into_iter().map(|p| p.split).filter(|s| !left.contains(&clean(&s.folder))).collect())
}

/// Never offer these folders again.
pub fn leave_splits(db: &Db, game: &str, folders: &[String]) -> Result<()> {
    let mut left: BTreeMap<String, ()> = db.setting_json::<Vec<String>>(&left_key(game))?.unwrap_or_default().into_iter().map(|f| (f, ())).collect();
    left.extend(folders.iter().map(|f| (clean(f), ())));
    db.set_setting_json(&left_key(game), &left.into_keys().collect::<Vec<_>>())
}

// ── finding them ──

/// Icons and other pictures of the menus, by what their author called them.
fn is_icons(m: &ModEntry, inside: &str, f: &QuickFacts) -> bool {
    if !f.draws.is_empty() { return false; }
    let inis = ini::mod_inis(Path::new(&m.path)).into_iter().map(|(_, rel)| rel).collect::<Vec<_>>().join(" ");
    let said = format!("{inside} {inis}").to_lowercase();
    ["icon", "portrait", "splash", "avatar", "namecard", "banner"].iter().any(|w| said.contains(w))
        || said.split(|c: char| !c.is_alphanumeric()).any(|w| matches!(w, "ui" | "hud" | "card" | "cards"))
}

/// The part of `rel` below the folder `of`.
fn below<'a>(of: &str, rel: &'a str) -> &'a str { rel.strip_prefix(of).map_or(rel, |r| r.trim_start_matches('/')) }

fn plans(db: &Db, game: &str) -> Result<Vec<Plan>> {
    let (cx, rows, chars) = (ctx(db, game)?, list(db, game)?, matcher(db, game)?);
    let used: HashSet<String> = profile_rows(db, game)?.into_iter().filter(|(_, _, on)| *on).map(|(_, id, _)| id).collect();
    // every folder with mods in it, the outer ones first
    let mut folders: BTreeMap<&str, Vec<&ModEntry>> = BTreeMap::new();
    for m in rows.iter().filter(|m| !is_imm_rel(&m.rel_path)) {
        for (i, _) in m.rel_path.match_indices('/') { folders.entry(&m.rel_path[..i]).or_default().push(m); }
    }
    let (mut out, mut seen): (Vec<Plan>, Vec<String>) = (Vec::new(), Vec::new());
    for (rel, mods) in folders {
        if mods.len() < 2 || crate::nrmm::is_scaffold(rel) || seen.iter().any(|s| rel.starts_with(s.as_str())) { continue; }
        let dir = cx.root.join(rel);
        let Ok(here) = Listing::top(&dir) else { continue };
        let theirs = managers::own(&dir, &here.file_names());
        if theirs.managers.is_empty() { continue; }
        let found: Vec<Found> = mods.iter().map(|m| {
            let dir = PathBuf::from(&m.path);
            Found { here: Listing::top(&dir).unwrap_or_default(), dir, rel: m.rel_path.clone(), name_hint: String::new(), ini_off: false, around: None }
        }).collect();
        let who: HashSet<String> = mods.iter().filter_map(|m| m.character.as_deref()).map(str::to_lowercase).collect();
        if who.len() > 1 || !are_parts(rel, &found, theirs.gb_mod_id, Some(&chars)) { continue; }
        seen.push(format!("{rel}/"));

        let facts = ini::quick_facts_all(&mods.iter().map(|m| Path::new(m.path.as_str())).collect::<Vec<_>>());
        let (icons, parts): (Vec<_>, Vec<_>) = mods.into_iter().zip(facts).partition(|(m, f)| is_icons(m, below(rel, &m.rel_path), f));
        // the outermost folders that hold only icons
        let mut apart: Vec<String> = icons.iter().map(|(m, _)| {
            let mut top = m.rel_path.as_str();
            while let Some((up, _)) = top.rsplit_once('/').filter(|(up, _)| *up != rel && !parts.iter().any(|(p, _)| p.rel_path.starts_with(&format!("{up}/")))) { top = up; }
            top.to_string()
        }).collect();
        apart.sort();
        apart.dedup();
        // a pack of icons in a folder of its own is one mod too
        if let (true, [one]) = (icons.len() > 1, apart.as_slice()) { out.extend(plan(&cx, one, icons, Vec::new(), &used, &chars)); }
        out.extend(plan(&cx, rel, parts, apart, &used, &chars));
    }
    Ok(out)
}

/// What putting the mods in the folder `rel` together makes. None when they don't belong together: just looks of one
/// thing, which the player picks between as they are, or folders that wouldn't each be one part of it.
fn plan(cx: &Ctx, rel: &str, mut mods: Vec<(&ModEntry, QuickFacts)>, apart: Vec<String>, used: &HashSet<String>, chars: &Matcher) -> Option<Plan> {
    if mods.len() < 2 { return None; }
    let dir = cx.root.join(rel);
    mods.sort_by_cached_key(|(m, f)| (!m.enabled, !used.contains(&m.id), std::cmp::Reverse(f.draws.len()), m.rel_path.to_lowercase()));
    let by_ini = mods.iter().filter(|(m, _)| only_off_inis(Path::new(&m.path))).count();
    if by_ini > 0 && by_ini < mods.len() { return None; }
    // one that is on or waits its turn in game belongs on, one that is off by hand stays off. With all of them off it's
    // the whole that is off
    let any = mods.iter().any(|(m, _)| m.loaded());
    let mut shown: Vec<&QuickFacts> = Vec::new();
    let parts: Vec<SplitPart> = mods.iter().map(|(m, f)| {
        let first = !shown.iter().any(|s| same_look(s, f));
        if first { shown.push(f); }
        SplitPart { id: m.id.clone(), name: m.name.clone(), now: m.enabled, on: first && (!any || m.loaded()) }
    }).collect();
    if shown.len() < 2 { return None; }

    let mut here = Listing::whole(&dir);
    for a in &apart { leave_out(&mut here, &cx.root.join(a)); }
    let folders: Vec<String> = here.part_folders().into_iter().filter_map(|s| rel_of(&dir, &s.path)).collect();
    let inside = |m: &ModEntry, f: &str| { let r = below(rel, &m.rel_path); r == f || r.starts_with(&format!("{f}/")) };
    if folders.len() != mods.len() || !folders.iter().all(|f| mods.iter().filter(|(m, _)| inside(m, f)).count() == 1) { return None; }

    let mods: Vec<ModEntry> = mods.into_iter().map(|(m, _)| m.clone()).collect();
    let (sc, picture) = whole(&dir, &mods, chars);
    let preview = picture.as_ref().map(|p| p.to_string_lossy().into_owned()).or_else(|| pick_preview(&dir, &here, &here.file_names(), &sc));
    let split = Split {
        folder: rel.to_string(), name: sc.name.clone(), character: sc.character.clone(), preview, page: sc.source.as_ref().map(|s| s.mod_id), nsfw: sc.nsfw, parts,
        apart: apart.iter().map(|a| display_folder(a.rsplit('/').next().unwrap_or(a)).to_string()).collect(),
    };
    Some(Plan { split, dir, mods, apart, sc, picture })
}

/// Take the folder `gone` out of a listing.
fn leave_out(l: &mut Listing, gone: &Path) {
    l.all.retain(|s| s.path != gone);
    for s in &mut l.all { if gone.starts_with(&s.path) { leave_out(&mut s.inside, gone); } }
}

/// The details of the whole: the lead's, what only another part has, then what the other manager knows. It has the
/// other manager's name for it, or the folder's, unless the player named the lead. With the picture to copy up, when a
/// part has one of its own.
fn whole(dir: &Path, mods: &[ModEntry], chars: &Matcher) -> (Sidecar, Option<PathBuf>) {
    let side: Vec<Sidecar> = mods.iter().map(|m| sidecar_of_entry(Path::new(&m.path), m).unwrap_or_else(|_| from_row(m))).collect();
    let lead = &side[0];
    let mut sc = Sidecar { variant: None, preview: None, custom_preview: None, preview_backups: Vec::new(), off_with_parent: false, ..lead.clone() };
    sc.source = side.iter().find_map(|s| s.source.clone());
    sc.version = side.iter().find_map(|s| s.version.clone());
    sc.outfit = side.iter().find_map(|s| s.outfit.clone());
    sc.parent = lead.parent.clone().filter(|p| !mods.iter().any(|m| &m.id == p));
    let mut notes: Vec<&str> = Vec::new();
    for s in &side {
        for n in s.notes.as_deref().map(str::trim).filter(|n| !n.is_empty()) { if !notes.contains(&n) { notes.push(n); } }
        for t in &s.tags { if !sc.tags.iter().any(|x| x.eq_ignore_ascii_case(t)) { sc.tags.push(t.clone()); } }
        sc.favorite |= s.favorite;
        sc.nsfw |= s.nsfw;
        sc.no_auto_fix |= s.no_auto_fix;
    }
    sc.notes = (!notes.is_empty()).then(|| notes.join("\n"));

    let folder = name_of(dir);
    let mut called = display_folder(&folder);
    if let Some((stem, ext)) = called.rsplit_once('.') { if ["zip", "rar", "7z"].iter().any(|e| ext.eq_ignore_ascii_case(e)) { called = stem; } }
    let named = !mods[0].rel_path.split('/').any(|p| display_folder(p).eq_ignore_ascii_case(lead.name.trim()));
    sc.name = called.to_string();
    if let Some(f) = managers::read(dir) { managers::merge(&mut sc, &f, chars, called, true); }
    if named { sc.name = lead.name.clone(); }
    if lead.character.is_some() { sc.character = lead.character.clone(); }
    sc.installed_at = lead.installed_at;

    let own = mods.iter().zip(&side).find_map(|(m, s)| custom_preview_path(Path::new(&m.path), s));
    if let Some(p) = own { sc.custom_preview = Some(name_of(&p)); return (sc, Some(p)); }
    if sc.preview.is_some() { return (sc, None); }
    // the lead's picture: a link stays one, a file right in its folder comes up
    let Some(p) = lead.preview.clone() else { return (sc, None) };
    let file = Path::new(&mods[0].path).join(&p);
    let up = !p.contains(['/', '\\', ':']) && preview_ext(&p).is_some() && file.is_file() && !dir.join(&p).exists();
    if up || p.starts_with("http") { sc.preview = Some(p); }
    (sc, up.then_some(file))
}

// ── putting them together, and back ──

fn profile_rows(db: &Db, game: &str) -> Result<Vec<(i64, String, bool)>> {
    let mut st = db.conn.prepare("SELECT m.profile_id, m.mod_id, m.enabled FROM profile_mods m JOIN profiles p ON p.id = m.profile_id WHERE p.game = ?1")?;
    let v = st.query_map([game], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, i64>(2)? != 0)))?.collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(v)
}

fn profile_var_rows(db: &Db, game: &str) -> Result<Vec<(i64, String, VarValue)>> {
    let mut st = db.conn.prepare("SELECT v.profile_id, v.mod_id, v.ini, v.var, v.value FROM profile_vars v JOIN profiles p ON p.id = v.profile_id WHERE p.game = ?1")?;
    let v = st.query_map([game], |r| Ok((r.get(0)?, r.get(1)?, VarValue { ini: r.get(2)?, var: r.get(3)?, value: r.get(4)? })))?.collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(v)
}

/// These mods' saved options and places in profiles, in place of the ones the mods `ids` have now.
fn put_rows(db: &Db, game: &str, ids: &[String], b: &SplitBack) -> Result<()> {
    let tx = db.conn.unchecked_transaction()?;
    for id in ids {
        // "<id>/<part>": the options of a part that is off
        tx.execute("DELETE FROM mod_vars WHERE game = ?1 AND (mod_id = ?2 OR substr(mod_id, 1, length(?2) + 1) = ?2 || '/')", params![game, id])?;
        for t in ["profile_mods", "profile_vars"] {
            tx.execute(&format!("DELETE FROM {t} WHERE mod_id = ?2 AND profile_id IN (SELECT id FROM profiles WHERE game = ?1)"), params![game, id])?;
        }
    }
    for (id, v) in &b.vars { tx.execute("INSERT OR REPLACE INTO mod_vars (game, mod_id, ini, var, value) VALUES (?1, ?2, ?3, ?4, ?5)", params![game, id, v.ini, v.var, v.value])?; }
    // a profile deleted since stays gone
    for (p, id, on) in &b.profiles { tx.execute("INSERT OR REPLACE INTO profile_mods (profile_id, mod_id, enabled) SELECT id, ?2, ?3 FROM profiles WHERE id = ?1", params![p, id, *on as i64])?; }
    for (p, id, v) in &b.profile_vars {
        tx.execute("INSERT OR REPLACE INTO profile_vars (profile_id, mod_id, ini, var, value) SELECT id, ?2, ?3, ?4, ?5 FROM profiles WHERE id = ?1", params![p, id, v.ini, v.var, v.value])?;
    }
    tx.commit()?;
    Ok(())
}

/// Make each of these folders (`splits`) one mod, and don't offer them again. One that can't be put together (a file in
/// use) is said in a note and stays as it is.
pub fn put_together(db: &Shared, game: &str, folders: &[String]) -> Result<SplitsDone> {
    let _hold = crate::watch::hold(game);
    let mut out = SplitsDone::default();
    let (mut states, mut done): (Vec<ModState>, Vec<Plan>) = (Vec::new(), Vec::new());
    {
        let d = lock(db)?;
        let cx = ctx(&d, game)?;
        let mut all: Vec<Plan> = plans(&d, game)?.into_iter().filter(|p| folders.contains(&p.split.folder)).collect();
        // the inner ones first: icons in a folder of their own are one mod before that folder goes out of the whole
        all.sort_by_key(|p| std::cmp::Reverse(p.split.folder.matches('/').count()));
        // as skins of their own they take turns in game: each whole gets a place there afterwards
        let was: Vec<Vec<ModState>> = all.iter().map(|p| states_of(&d, game, &p.mods)).collect();
        let turns: Vec<String> = was.iter().flatten().filter(|s| s.live.is_some_and(|l| l.1 > 0)).map(|s| s.id.clone()).collect();
        if !turns.is_empty() { crate::progress::aside(0.0, 0.3, || crate::live::take_out(&d, game, &turns))?; }
        crate::progress::part(0.3, 0.5, || -> Result<()> {
            for (p, was) in crate::progress::each(all.into_iter().zip(was).collect::<Vec<_>>()) {
                match together(&d, &cx, &p, &was) {
                    Ok(b) => {
                        // none of them on: ready in game when one of them was
                        let waits = was.iter().find(|s| s.standby).and_then(|s| s.live);
                        states.extend(was.into_iter().find(|s| s.id == b.lead).map(|s| if s.on || waits.is_none() { s } else { ModState { standby: true, live: waits, ..s } }));
                        out.undo.push(b);
                        done.push(p);
                    }
                    Err(e) => { states.extend(was); out.notes.push(format!("Couldn't put {} together: {e}", p.split.name)); }
                }
            }
            Ok(())
        })?;
        leave_splits(&d, game, &done.iter().map(|p| p.split.folder.clone()).collect::<Vec<_>>())?;
    }
    crate::progress::aside(0.5, 0.8, || scan(db, game))?;
    let d = lock(db)?;
    for p in &done {
        for (m, part) in p.mods.iter().zip(&p.split.parts) {
            let at = below(&p.split.folder, &m.rel_path);
            let Some(now) = self::parts(&d, game, &p.mods[0].id)?.into_iter().find(|x| at == x.folder || at.starts_with(&format!("{}/", x.folder))) else { continue };
            if now.enabled != part.on { set_part(&d, game, &p.mods[0].id, &now.folder, part.on)?; }
        }
        out.mods.push(p.mods[0].id.clone());
    }
    if !states.is_empty() { out.notes.extend(crate::progress::aside(0.8, 1.0, || states::put(&d, game, &ModStates { mods: states, live_all: None }))?.notes); }
    Ok(out)
}

/// How these mods are now, for `states::put`.
pub(crate) fn states_of(db: &Db, game: &str, mods: &[ModEntry]) -> Vec<ModState> {
    let live = crate::live::places(db, game);
    mods.iter().map(|m| ModState {
        id: m.id.clone(), name: m.name.clone(), on: m.enabled, standby: m.standby, live: Some(live.get(&m.id).copied().unwrap_or_default()),
        off_with_parent: m.parent.is_some() && off_with_parent(m),
    }).collect()
}

/// The folder of a plan as one mod, on disk and in what is kept by id. When a step fails, all of it goes back.
fn together(db: &Db, cx: &Ctx, p: &Plan, was: &[ModState]) -> Result<SplitBack> {
    let game = cx.game.as_str();
    let ids: Vec<String> = p.mods.iter().map(|m| m.id.clone()).collect();
    let mine = |id: &String| ids.iter().any(|i| id == i || id.strip_prefix(i.as_str()).is_some_and(|r| r.starts_with('/')));
    let mut b = SplitBack {
        folder: p.split.folder.clone(), lead: ids[0].clone(), states: was.to_vec(),
        mods: p.mods.iter().map(|m| Ok(SidecarBack { rel: m.rel_path.clone(), sidecar: sidecar_of_entry(Path::new(&m.path), m)? })).collect::<Result<_>>()?,
        profiles: profile_rows(db, game)?.into_iter().filter(|(_, id, _)| mine(id)).collect(),
        profile_vars: profile_var_rows(db, game)?.into_iter().filter(|(_, id, _)| mine(id)).collect(),
        ..Default::default()
    };
    for (id, v) in all_vars(db, game)? { if mine(&id) { b.vars.push((id, v)); } }
    let done = (|| -> Result<()> {
        for a in &p.apart {
            let from = cx.root.join(a);
            for m in list(db, game)?.iter().filter(|m| m.loaded() && (m.rel_path == *a || m.rel_path.starts_with(&format!("{a}/")))) { stash_from_ini(db, cx, m); }
            let to = unique_child(p.dir.parent().unwrap_or(&cx.root), &name_of(&from));
            let rel = rel_of(&cx.root, &to).unwrap_or_default();
            move_out(db, cx, a, &rel)?;
            b.moved.push((a.clone(), rel));
        }
        crate::watch::expect(game, &[&p.dir]);
        if let Some(pic) = &p.picture {
            let to = p.dir.join(name_of(pic));
            if !to.exists() { fs::copy(pic, &to)?; b.copied = Some(name_of(&to)); }
        }
        write_sidecar(&p.dir, &p.sc)?;
        for m in &p.mods {
            match fs::remove_file(Path::new(&m.path).join(SIDECAR_FILE)) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()), _ => {} }
        }
        for m in list(db, game)?.iter().filter(|m| !ids.contains(&m.id) && m.parent.as_ref().is_some_and(|x| ids[1..].contains(x))) {
            let Some(sc) = read_sidecar(Path::new(&m.path)) else { continue };
            b.children.push(SidecarBack { rel: m.rel_path.clone(), sidecar: sc.clone() });
            write_sidecar(Path::new(&m.path), &Sidecar { parent: Some(ids[0].clone()), ..sc })?;
        }
        put_rows(db, game, &ids, &as_parts(&b, p))
    })();
    if let Err(e) = done {
        if let Err(back) = take_back(db, cx, &b) { crate::logs::warn(format!("couldn't undo half of putting {} together: {back}", p.split.name)); }
        return Err(e);
    }
    Ok(b)
}

/// Move a folder with mods in it, both given from Mods, with their rows.
fn move_out(db: &Db, cx: &Ctx, from: &str, to: &str) -> Result<()> {
    let (a, b) = (cx.root.join(from), cx.root.join(to));
    crate::watch::expect(&cx.game, &[&a, &b]);
    rename_dir(&a, &b)?;
    move_rows(db, cx, from, to, &mut Vec::new())
}

fn all_vars(db: &Db, game: &str) -> Result<Vec<(String, VarValue)>> {
    let mut st = db.conn.prepare("SELECT mod_id, ini, var, value FROM mod_vars WHERE game = ?1")?;
    let v = st.query_map([game], |r| Ok((r.get(0)?, VarValue { ini: r.get(1)?, var: r.get(2)?, value: r.get(3)? })))?.collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(v)
}

/// The mods' saved options and places in profiles as the whole has them: on in a profile that had any of them on, each
/// option under its part's folder, and those of a part that starts off where `set_part` looks for them.
fn as_parts(b: &SplitBack, p: &Plan) -> SplitBack {
    let at = |id: &str| p.mods.iter().zip(&p.split.parts).find(|(m, _)| id == m.id || id.starts_with(&format!("{}/", m.id)));
    let moved = |id: &str, v: &VarValue| at(id).map(|(m, _)| {
        let part = if id == m.id { String::new() } else { format!("{}/", &id[m.id.len() + 1..]) };
        VarValue { ini: format!("{}/{part}{}", below(&p.split.folder, &m.rel_path), v.ini).to_lowercase(), ..v.clone() }
    });
    let mut out = SplitBack::default();
    for (id, v) in &b.vars {
        let Some((m, part)) = at(id) else { continue };
        if part.on || *id != m.id { out.vars.extend(moved(id, v).map(|v| (b.lead.clone(), v))); }
        else { out.vars.push((format!("{}/{}", b.lead, display_folder(&m.folder).to_lowercase()), v.clone())); }
    }
    let mut on: BTreeMap<i64, bool> = BTreeMap::new();
    for (profile, _, is) in &b.profiles { *on.entry(*profile).or_default() |= is; }
    out.profiles = on.into_iter().map(|(profile, is)| (profile, b.lead.clone(), is)).collect();
    out.profile_vars = b.profile_vars.iter().filter_map(|(profile, id, v)| Some((*profile, b.lead.clone(), moved(id, v)?))).collect();
    out
}

/// Undo `put_together`: every part is the mod it was, with its details, its state, its options and its profiles.
pub fn take_apart(db: &Shared, game: &str, undo: &[SplitBack]) -> Result<ModChange> {
    let _hold = crate::watch::hold(game);
    {
        let d = lock(db)?;
        let cx = ctx(&d, game)?;
        if undo.iter().any(|b| !get(&d, game, &b.lead).is_ok_and(|m| Path::new(&m.path).is_dir())) {
            return Err(Error::Gone("The mods were moved or removed since, so they stay as they are".into()));
        }
        let live = crate::live::places(&d, game);
        let turns: Vec<String> = undo.iter().map(|b| b.lead.clone()).filter(|i| live.contains_key(i)).collect();
        if !turns.is_empty() { crate::live::take_out(&d, game, &turns)?; }
        crate::progress::part(0.0, 0.5, || -> Result<()> { for b in crate::progress::each(undo.iter().rev()) { take_back(&d, &cx, b)?; } Ok(()) })?;
    }
    crate::progress::aside(0.5, 0.8, || scan(db, game))?;
    crate::progress::aside(0.8, 1.0, || states::put(&*lock(db)?, game, &ModStates { mods: undo.iter().flat_map(|b| b.states.clone()).collect(), live_all: None }))
}

/// The files and the rows of one folder as `b` has them.
fn take_back(db: &Db, cx: &Ctx, b: &SplitBack) -> Result<()> {
    let game = cx.game.as_str();
    let dir = cx.root.join(&b.folder);
    // turned on or off since, its folder has another name
    if !dir.is_dir() { rename_dir(Path::new(&get(db, game, &b.lead)?.path), &dir)?; }
    crate::watch::expect(game, &[&dir]);
    for m in &b.mods {
        let to = cx.root.join(&m.rel);
        if to.is_dir() { continue; }
        let (up, own) = (to.parent().unwrap_or(&dir), name_of(&to));
        let now = fs::read_dir(up)?.flatten().map(|e| e.path()).find(|p| p.is_dir() && display_folder(&name_of(p)).eq_ignore_ascii_case(display_folder(&own)));
        if let Some(now) = now { rename_dir(&now, &to)?; }
    }
    for f in std::iter::once(SIDECAR_FILE).chain(b.copied.as_deref()) { let _ = fs::remove_file(dir.join(f)); }
    for m in b.mods.iter().chain(&b.children) { write_sidecar(&cx.root.join(&m.rel), &m.sidecar)?; }
    for (from, to) in b.moved.iter().rev() { move_out(db, cx, to, from)?; }
    put_rows(db, game, &b.mods.iter().map(|m| m.sidecar.id.clone()).collect::<Vec<_>>(), b)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{by_name, Tree};
    use super::*;

    const FACE: &str = "[Constants]\nglobal persist $eyes = 0\n[TextureOverrideFace]\nhash = 0f0f0f0f\nthis = ResourceFace\n[ResourceFace]\nfilename = face.dds\n";
    fn body(hash: &str) -> String { format!("[Constants]\nglobal persist $coat = 0\n[TextureOverrideBody]\nhash = {hash}\nib = ResourceIB\ndrawindexed = auto\n[ResourceIB]\nfilename = body.ib\n") }

    /// Mods found one by one in folders that a manager keeps as one: its file comes after the first scan, as it did
    /// for a gachamod that didn't read it.
    fn split(tag: &str, mods: &[(&str, &str)], kept: &[&str]) -> (Tree, Shared) {
        let t = Tree::new(tag);
        for (rel, ini) in mods { fs::write(t.add(rel).join("mod.ini"), ini).unwrap(); }
        let db = t.db();
        scan(&db, "zzz").unwrap();
        for (i, rel) in kept.iter().enumerate() {
            let text = format!(r#"{{"id":"x{i}","location":"D:/x","modName":"Pack {i}","author":"Ren","url":"https://gamebanana.com/mods/{}"}}"#, 70 + i);
            fs::write(t.root.join("ZZMI/Mods").join(rel).join("mod.json"), text).unwrap();
        }
        (t, db)
    }

    fn id(db: &Shared, name: &str) -> String { by_name(&list(&db.lock().unwrap(), "zzz").unwrap(), name).id.clone() }

    /// Everything the player has: each mod with its details, state and parts, the options and the profiles.
    fn picture(root: &Path, db: &Shared) -> Vec<String> {
        let d = db.lock().unwrap();
        let places = crate::live::places(&d, "zzz");
        let mut out: Vec<String> = list(&d, "zzz").unwrap().into_iter().map(|m| {
            let mut sc = read_sidecar(Path::new(&m.path)).unwrap();
            sc.off_with_parent = false;
            let inis: Vec<String> = ini::mod_inis(Path::new(&m.path)).into_iter().map(|(p, rel)| format!("{rel}: {}", fs::read_to_string(p).unwrap())).collect();
            format!("{} on={} standby={} parts={} live={:?}\n{sc:?}\n{inis:?}", m.rel_path, m.enabled, m.standby, m.parts, places.get(&m.id))
        }).collect();
        out.push(format!("{:?}", all_vars(&d, "zzz").unwrap()));
        let (mut a, mut b) = (profile_rows(&d, "zzz").unwrap(), profile_var_rows(&d, "zzz").unwrap());
        a.sort();
        b.sort_by_key(|r| format!("{r:?}"));
        out.push(format!("{a:?} {b:?} {}", fs::read_to_string(root.join("ZZMI/d3dx_user.ini")).unwrap_or_default()));
        out
    }

    /// Body and face are one mod again: named as the other manager had it, with its page, the player's own details,
    /// options and profiles, and on when one of them was. Undo gives back both, as they were.
    #[test]
    fn parts_go_back_together_with_everything_they_had() {
        let (t, db) = split("splits", &[("Ellen Joe/seed.rar/Inner/body", &body("0011aabb")), ("Ellen Joe/seed.rar/Inner/face", FACE), ("Ellen Joe/Coat", &body("2222aabb"))], &["Ellen Joe/seed.rar"]);
        fs::write(t.root.join("ZZMI/d3dx_user.ini"), "[Constants]\r\n$\\mods\\ellen joe\\seed.rar\\inner\\body\\mod.ini\\coat = 2\r\n").unwrap();
        let (b, f) = (id(&db, "body"), id(&db, "face"));
        {
            let d = db.lock().unwrap();
            update_meta(&d, "zzz", &f, &MetaPatch { notes: Some("Blue eyes".into()), tags: Some(vec!["mine".into()]), favorite: Some(true), ..Default::default() }).unwrap();
            set_enabled_with(&d, "zzz", &[f.clone()], false, Some(false)).unwrap();
            stash_vars(&d, "zzz", &f, &[VarValue { ini: "mod.ini".into(), var: "eyes".into(), value: "1".into() }]).unwrap();
            let (one, two) = (profiles::create(&d, "zzz", "With body", None).unwrap(), profiles::create(&d, "zzz", "With face", None).unwrap());
            profiles::set_mods(&d, one.id, &[f.clone()], false).unwrap();
            profiles::set_mods(&d, two.id, &[b.clone()], false).unwrap();
            profiles::set_mods(&d, two.id, &[f.clone()], true).unwrap();
        }
        let before = picture(&t.root, &db);
        let found = splits(&db.lock().unwrap(), "zzz").unwrap();
        assert_eq!(found.iter().map(|s| (s.folder.as_str(), s.name.as_str(), s.parts.iter().map(|p| (p.name.as_str(), p.on)).collect::<Vec<_>>())).collect::<Vec<_>>(),
            [("Ellen Joe/seed.rar", "Pack 0", vec![("body", true), ("face", false)])]);

        let done = put_together(&db, "zzz", &[found[0].folder.clone()]).unwrap();
        assert_eq!((done.mods.as_slice(), done.notes.len()), ([b.clone()].as_slice(), 0), "{:?}", done.notes);
        {
            let d = db.lock().unwrap();
            let all = list(&d, "zzz").unwrap();
            let m = by_name(&all, "Pack 0");
            assert_eq!((all.len(), m.rel_path.as_str(), m.enabled, m.parts, m.source.as_ref().map(|s| s.mod_id), m.favorite), (2, "Ellen Joe/seed.rar", true, 2, Some(70), true));
            assert_eq!((m.notes.as_deref(), m.tags.as_slice()), (Some("Blue eyes"), ["mine".to_string()].as_slice()));
            // the face was turned off by the player and stays off, with its option waiting for it
            assert_eq!(parts(&d, "zzz", &b).unwrap().into_iter().map(|p| (p.name, p.enabled)).collect::<Vec<_>>(), [("body".to_string(), true), ("face".to_string(), false)]);
            let on = set_part(&d, "zzz", &b, "Inner/DISABLED face", true).unwrap();
            assert_eq!(on.ini_count, 2);
            let vars = saved_vars(&d, "zzz", &b).unwrap();
            assert!(["inner/body/mod.ini", "inner/face/mod.ini"].iter().all(|i| vars.iter().any(|v| v.ini == *i)), "{vars:?}");
            set_part(&d, "zzz", &b, "Inner/face", false).unwrap();
            // both profiles had a part of it on
            assert!(profile_rows(&d, "zzz").unwrap().iter().filter(|(_, m, _)| *m == b).all(|(_, _, on)| *on));
            assert!(profile_rows(&d, "zzz").unwrap().iter().all(|(_, m, _)| *m != f));
            assert!(splits(&d, "zzz").unwrap().is_empty());
        }
        take_apart(&db, "zzz", &done.undo).unwrap();
        fs::write(t.root.join("ZZMI/d3dx_user.ini"), "[Constants]\r\n$\\mods\\ellen joe\\seed.rar\\inner\\body\\mod.ini\\coat = 2\r\n").unwrap();
        assert_eq!(picture(&t.root, &db), before);
        // answered once, the offer stays away
        assert!(splits(&db.lock().unwrap(), "zzz").unwrap().is_empty());
    }

    /// What doesn't belong together stays as it is: two looks of one thing, mods of two characters, and a character's
    /// folder. Icons beside an outfit stay a mod of their own, and icons in a folder of theirs are one.
    #[test]
    fn only_what_belongs_together() {
        let icon = |h: &str| format!("[TextureOverrideIcon]\nhash = {h}\nthis = ResourceA\n[ResourceA]\nfilename = a.dds\n");
        let (t, db) = split("splits-not", &[
            ("Ellen Joe/looks/Day", &body("0011aabb")), ("Ellen Joe/looks/Night", &body("0011aabb")),
            ("Ellen Joe/pack/In/ellen_outfit", &body("2222aabb")), ("Ellen Joe/pack/In/ellen_weapon", &body("3333aabb")), ("Ellen Joe/pack/In/ellen_icons", &icon("4444aabb")),
            ("Ellen Joe/art/Coat", &body("5555aabb")), ("Ellen Joe/art/Art/1 Portrait", &icon("6666aabb")), ("Ellen Joe/art/Art/2 Icon", &icon("7777aabb")),
            ("Team/Ellen maid", &body("8888aabb")), ("Team/Jane gym", &body("9999aabb")),
            ("Jane Doe/Suit", &body("aaaaaabb")), ("Jane Doe/Hat", &body("bbbbaabb")),
        ], &["Ellen Joe/looks", "Ellen Joe/pack", "Ellen Joe/art", "Team", "Jane Doe"]);
        let before = picture(&t.root, &db);
        let found = splits(&db.lock().unwrap(), "zzz").unwrap();
        let said: Vec<_> = found.iter().map(|s| (s.folder.as_str(), s.name.as_str(), s.parts.len(), s.apart.join(","))).collect();
        assert_eq!(said, [("Ellen Joe/art/Art", "Art", 2, String::new()), ("Ellen Joe/pack", "Pack 1", 2, "ellen_icons".to_string())]);
        let done = put_together(&db, "zzz", &found.iter().map(|s| s.folder.clone()).collect::<Vec<_>>()).unwrap();
        let now: Vec<(String, u32)> = list(&db.lock().unwrap(), "zzz").unwrap().into_iter().filter(|m| m.character.as_deref() == Some("Ellen Joe") && !m.rel_path.contains("Team")).map(|m| (m.rel_path, m.parts)).collect();
        assert_eq!(now, [("Ellen Joe/art/Art", 2), ("Ellen Joe/art/Coat", 0), ("Ellen Joe/ellen_icons", 0), ("Ellen Joe/looks/Day", 0), ("Ellen Joe/looks/Night", 0), ("Ellen Joe/pack", 2)].map(|(r, n)| (r.to_string(), n)));
        take_apart(&db, "zzz", &done.undo).unwrap();
        assert_eq!(picture(&t.root, &db), before);
    }

    /// Skins that switch in game take turns, so body and face were never on together. Together they have the place of the
    /// one that showed, and all of their files draw with it. Mods that were all off are off as a whole, with every part
    /// ready.
    #[test]
    fn skins_that_switch_in_game_become_one_skin() {
        let (t, db) = split("splits-live", &[("Ellen Joe/a.zip/body", &body("0011aabb")), ("Ellen Joe/a.zip/face", FACE), ("Ellen Joe/Coat", &body("0011aabb")),
            ("Ellen Joe/c.zip/DISABLED dress", &body("5555aabb")), ("Ellen Joe/c.zip/eyes", &FACE.replace("0f0f0f0f", "0e0e0e0e")),
            ("Jane Doe/b.zip/DISABLED hair", &body("3333aabb")), ("Jane Doe/b.zip/DISABLED suit", &body("4444aabb"))], &["Ellen Joe/a.zip", "Jane Doe/b.zip", "Ellen Joe/c.zip"]);
        let b = id(&db, "body");
        {
            let d = db.lock().unwrap();
            let ids = |names: &[&str]| { let all = list(&d, "zzz").unwrap(); names.iter().map(|n| by_name(&all, n).id.clone()).collect::<Vec<_>>() };
            crate::live::add(&d, "zzz", &ids(&["Coat", "body"])).unwrap();
            set_enabled(&d, "zzz", &[b.clone()], true).unwrap();
            crate::live::add(&d, "zzz", &ids(&["face", "eyes"])).unwrap();
            // the profile in use has them as they are now
            profiles::on_change(&d, "zzz", &ModChange { changed: list(&d, "zzz").unwrap(), ..Default::default() }).unwrap();
        }
        let before = picture(&t.root, &db);
        let place = crate::live::places(&db.lock().unwrap(), "zzz")[&b];
        let done = put_together(&db, "zzz", &["Ellen Joe/a.zip".into(), "Jane Doe/b.zip".into(), "Ellen Joe/c.zip".into()]).unwrap();
        assert_eq!(done.mods.len(), 3, "{:?}", done.notes);
        {
            let d = db.lock().unwrap();
            let all = list(&d, "zzz").unwrap();
            assert_eq!(crate::live::places(&d, "zzz")[&b], place);
            let gate = format!("g{} == {}", place.0, place.1);
            for f in ["body", "face"] { assert!(fs::read_to_string(t.root.join("ZZMI/Mods/Ellen Joe/a.zip").join(f).join("mod.ini")).unwrap().contains(&gate), "{f}"); }
            let on = |n: &str| { let m = by_name(&all, n); (m.enabled, m.standby, m.parts) };
            assert_eq!((on("Pack 0"), on("Coat"), on("Pack 1"), on("Pack 2")), ((true, false, 2), (false, true, 0), (false, false, 2), (true, false, 2)));
            let has = |n: &str| parts(&d, "zzz", &by_name(&all, n).id).unwrap().into_iter().map(|p| (p.name, p.enabled)).collect::<Vec<_>>();
            assert_eq!(has("Pack 1"), [("hair".to_string(), true), ("suit".to_string(), true)]);
            // the eyes were on next to the body (they change other parts), so the pack is, with the dress off as it was
            assert_eq!(has("Pack 2"), [("dress".to_string(), false), ("eyes".to_string(), true)]);
        }
        take_apart(&db, "zzz", &done.undo).unwrap();
        assert_eq!(picture(&t.root, &db), before);
    }
}
