//! What a player made of a mod that lives in its folder: its details, its keys, its parts and their own picture. A new
//! copy of the mod (an update, a download after a removal) takes it over, so it is read before the old folder goes.

use super::*;
use crate::keys::KeyChange;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Own {
    pub sidecar: Sidecar,
    pub keys: Vec<KeyChange>,
    /// gachamod made its keys work only while the character is on screen.
    pub on_screen: bool,
    pub parts: Vec<ModPart>,
    /// Its inis, to follow one that a new version calls something else.
    pub inis: Vec<String>,
    /// Folders in it that the new copy has as they are, so their inis keep their names.
    #[serde(skip)]
    pub stays: Vec<String>,
    /// The picture's bytes and type. The archive keeps it as a file (`archive.preview`).
    #[serde(skip)]
    pub picture: Option<(Vec<u8>, String)>,
}

impl Own {
    /// `dir`: where the mod's folder is now (in Mods or in the trash). An error when its details are there and can't be read: a new copy
    /// that took over less would drop the rest.
    pub fn of(dir: &Path, e: &ModEntry) -> Result<Own> {
        let mut sidecar = sidecar_of_entry(dir, e)?;
        if sidecar.character.is_none() { sidecar.character = e.character.clone(); }
        let picture = custom_preview_path(dir, &sidecar).and_then(|p| Some((fs::read(&p).ok()?, preview_ext(&name_of(&p))?)));
        let (keys, on_screen) = crate::keys::shared_changes(dir);
        Ok(Own { sidecar, keys, on_screen, parts: parts_in(dir), inis: crate::install::ini_set(dir), stays: Vec::new(), picture })
    }

    /// From an archive row written before the rest was kept.
    pub(super) fn of_entry(e: &ModEntry) -> Own {
        let e = e.clone();
        Own {
            sidecar: Sidecar {
                name: e.name, character: e.character, tags: e.tags, notes: e.notes, favorite: e.favorite, nsfw: e.nsfw, no_auto_fix: e.no_auto_fix,
                parent: e.parent, outfit: e.outfit_set.then(|| e.outfit.unwrap_or_else(|| "default".into())), ..Default::default()
            },
            ..Default::default()
        }
    }

    /// The player's details in the new copy's sidecar, which keeps its own page, version and install time.
    pub fn details(&self, sc: &mut Sidecar) {
        let own = self.sidecar.clone();
        if !own.name.trim().is_empty() { sc.name = own.name; }
        if own.character.as_deref().is_some_and(|c| !c.trim().is_empty()) { sc.character = own.character; }
        (sc.tags, sc.notes, sc.favorite) = (own.tags, own.notes, own.favorite);
        (sc.parent, sc.off_with_parent, sc.outfit) = (own.parent, own.off_with_parent, own.outfit);
        sc.nsfw |= own.nsfw;
        sc.no_auto_fix |= own.no_auto_fix;
        sc.versions = own.versions;
    }

    /// The name in the new copy (`now`: its inis) of one of the mod's inis.
    fn ini_in(&self, now: &[String], ini: &str) -> Option<String> {
        let stays = |i: &str| { let i = i.replace('\\', "/").to_lowercase(); self.stays.iter().any(|s| i.strip_prefix(&s.to_lowercase()).is_some_and(|r| r.starts_with('/'))) };
        if stays(ini) { return None; }
        let new = |of: &[String]| -> Vec<String> { of.iter().filter(|i| !stays(i)).cloned().collect() };
        let (was, now) = (new(&self.inis), new(now));
        crate::install::ini_here(ini, &now).or_else(|| match (was.as_slice(), now.as_slice()) { ([_], [one]) => Some(one.clone()), _ => None })
    }

    /// Its kept options, in gachamod and in the profiles, under the names its inis have in the new copy at `dir`. Before
    /// that copy goes on, which writes them for the game.
    pub fn options(&self, db: &Db, game: &str, id: &str, dir: &Path) -> Result<()> {
        let now = crate::install::ini_set(dir);
        let mut kept = kept_vars(db, game, id)?;
        for v in &mut kept { if let Some(at) = self.ini_in(&now, &v.ini) { v.ini = at; } }
        keep_vars(db, game, id, &kept, true)?;
        profiles::rename_inis(db, game, id, |ini| self.ini_in(&now, ini))
    }

    /// The player's keys and picture, once the new copy is in the library, which comes back as it is then. What doesn't
    /// fit it is said in `notes`.
    pub fn files(&self, db: &Db, game: &str, new: ModEntry, notes: &mut Vec<String>) -> ModEntry {
        if let Some((bytes, ext)) = &self.picture {
            if let Err(e) = set_preview(db, game, &new.id, bytes, ext) { crate::logs::warn(format!("the player's picture of {} didn't go into the new copy: {e}", new.name)); }
        }
        self.put_keys(db, game, &new, notes);
        get(db, game, &new.id).unwrap_or(new)
    }

    /// `files` for the keys alone. Comes back with the backup of the inis it changed.
    pub fn put_keys(&self, db: &Db, game: &str, new: &ModEntry, notes: &mut Vec<String>) -> Option<crate::backups::Backup> {
        let now = crate::install::ini_set(Path::new(&new.path));
        let mut keys = self.keys.clone();
        for k in &mut keys {
            let (KeyChange::Set { ini, .. } | KeyChange::Off { ini, .. }) = k;
            if let Some(at) = self.ini_in(&now, ini) { *ini = at; }
        }
        match crate::keys::apply_shared(db, game, &new.id, &keys, self.on_screen, &format!("Your key changes in the new copy of {}", new.name)) {
            Ok((backup, note)) => { notes.extend(note); backup }
            Err(e) => { notes.push(format!("Couldn't make {}'s key changes: {e}", new.name)); None }
        }
    }
}
