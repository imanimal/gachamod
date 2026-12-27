//! Where the parts of a mod came from. An update brings a new copy of the mod, and only what came from the mod itself goes
//! with the old one: the mods the player combined with it (parts.rs `merge`) and the folders they put into it stay. So a
//! folder that becomes a part gets a small file that says so (`PART_FILE`), which goes along when the player renames or
//! moves it. A part without one was combined by an older gachamod or put there by hand, so nobody can tell.

use super::*;
use crate::model::ModSource;

pub(crate) const PART_FILE: &str = ".gachamod-part.json";

/// What `PART_FILE` says.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct PartMark {
    /// It came with the mod around it, so an update of that mod replaces it.
    pub own: bool,
    /// Which folder of the download it is (`Sidecar::variant`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub variant: Option<String>,
    /// The page it had as a mod of its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<ModSource>,
}

impl PartMark {
    /// Write it into the part's folder. Without it an update keeps the part, so a failure is only noted.
    pub fn put(&self, part: &Path) {
        let done = serde_json::to_string_pretty(self).map_err(Error::from).and_then(|t| crate::xxmi::write_atomic(&part.join(PART_FILE), t.as_bytes()));
        if let Err(e) = done { crate::logs::warn(format!("couldn't note where the part {} came from: {e}", part.display())); }
    }

    fn of(part: &Path) -> Option<PartMark> { serde_json::from_slice(&fs::read(part.join(PART_FILE)).ok()?).ok() }
}

/// These two mods came in one download, so an update brings both again. None when they have one page and nobody knows of which
/// file each is.
pub(super) fn same_download(a: Option<&ModSource>, b: Option<&ModSource>) -> Option<bool> {
    match (a, b) {
        (Some(a), Some(b)) if a.mod_id == b.mod_id => Some(a.file_id? == b.file_id?),
        _ => Some(false),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum CameFrom {
    /// The mod itself.
    Mod,
    /// Another mod, combined with it.
    Player,
    Unknown,
}

/// A folder of a mod that came from one place.
#[derive(Clone, Debug)]
pub(crate) struct Piece {
    /// Its path inside the mod, forward slashes. "" when it is the mod's folder itself.
    pub rel: String,
    /// The folder's name without DISABLED.
    pub name: String,
    pub on: bool,
    pub from: CameFrom,
    pub variant: Option<String>,
}

/// The mod in `dir` by where its folders came from. A folder whose parts all came from the mod is one piece.
pub(crate) fn pieces(dir: &Path) -> Vec<Piece> { sort_out(&Listing::whole(dir), "", "") }

/// The mod in `dir` holds something its page may not have.
pub(crate) fn holds_others(dir: &Path) -> bool { pieces(dir).iter().any(|p| p.from != CameFrom::Mod) }

/// A folder in it, however deep, says where it came from.
fn says(l: &Listing) -> bool { l.all.iter().any(|s| s.name == PART_FILE) || l.dirs().any(|d| says(&d.inside)) }

fn sort_out(l: &Listing, rel: &str, folder: &str) -> Vec<Piece> {
    let piece = |rel: String, folder: &str, from, variant| Piece { rel, name: display_folder(folder).to_string(), on: !is_disabled_name(folder), from, variant };
    // a part that is a link to a folder elsewhere counts like the others
    let linked: Vec<(&listing::Seen, Listing)> = l.all.iter().filter(|s| s.kind == Kind::Link && s.path.is_dir()).map(|s| (s, Listing::whole(&s.path))).collect();
    let kids: Vec<(&listing::Seen, &Listing)> = l.dirs().map(|s| (s, &s.inside)).chain(linked.iter().map(|(s, i)| (*s, i)))
        .filter(|(s, i)| !skip_dir(&s.name) && i.holds_mod()).collect();
    let at = |s: &listing::Seen| if rel.is_empty() { s.name.clone() } else { format!("{rel}/{}", s.name) };
    let whole = || piece(rel.to_string(), folder, CameFrom::Mod, None);
    let marked = kids.iter().any(|(_, i)| says(i));
    let own_part = marked && kids.iter().any(|(s, _)| PartMark::of(&s.path).is_some_and(|m| m.own));
    if !own_part && l.all.iter().any(|s| s.kind == Kind::File && listing::is_mod_file(&s.name)) {
        // it is a mod by itself, and only a part that says it is another mod's isn't its own
        let others = kids.iter().filter(|(_, i)| marked && says(i)).flat_map(|(s, i)| match PartMark::of(&s.path) {
            Some(m) if !m.own => vec![piece(at(s), &s.name, CameFrom::Player, None)],
            _ => sort_out(i, &at(s), &s.name).into_iter().filter(|p| p.from == CameFrom::Player).collect(),
        });
        return std::iter::once(whole()).chain(others).collect();
    }
    if !marked {
        return match kids.as_slice() {
            [] => vec![whole()],
            // a folder around all of it
            [(s, i)] => sort_out(i, &at(s), &s.name),
            _ => kids.iter().map(|(s, _)| piece(at(s), &s.name, CameFrom::Unknown, None)).collect(),
        };
    }
    let mut out = Vec::new();
    for (s, i) in kids {
        match PartMark::of(&s.path) {
            Some(m) if !m.own => out.push(piece(at(s), &s.name, CameFrom::Player, None)),
            Some(m) => {
                let mut inside = sort_out(i, &at(s), &s.name);
                if inside.iter().all(|p| p.from == CameFrom::Mod) { inside = vec![piece(at(s), &s.name, CameFrom::Mod, None)]; }
                for p in inside.iter_mut().filter(|p| p.rel == at(s)) { p.variant = m.variant.clone(); }
                out.extend(inside);
            }
            None if says(i) => out.extend(sort_out(i, &at(s), &s.name)),
            None => out.push(piece(at(s), &s.name, CameFrom::Unknown, None)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_download_is_the_same_only_when_both_say_which() {
        let of = |page, file| ModSource { mod_id: page, file_id: file, ..Default::default() };
        let with = |other: Option<ModSource>| same_download(Some(&of(7, Some(1))), other.as_ref());
        assert_eq!(with(Some(of(7, Some(1)))), Some(true));
        for other in [Some(of(7, Some(2))), Some(of(8, Some(1))), Some(of(8, None)), None] { assert_eq!(with(other), Some(false)); }
        assert_eq!(with(Some(of(7, None))), None);
        assert_eq!(same_download(None, None), Some(false));
    }
}
