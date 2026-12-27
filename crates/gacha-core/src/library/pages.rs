//! The GameBanana page of a mod that came without one (put in by hand, brought from another manager): set when its picture
//! is one of that page's (src/lib/findPage.ts), and taken away again.

use super::*;
use crate::model::ModSource;

/// A mod and its page, or None to take the page away.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageLink { pub id: String, pub source: Option<ModSource> }

/// Set or take away the pages of these mods, and give back the ones that changed. A page taken away isn't found again by
/// itself (`Sidecar::no_page`). `itself`: nobody picked it, so a mod that has a page by now or had one taken away stays as it is.
pub fn set_pages(db: &Db, game: &str, links: &[PageLink], itself: bool) -> Result<Vec<ModEntry>> {
    let mut out = Vec::new();
    for l in links {
        let Ok(mut e) = get(db, game, &l.id) else { continue };
        let dir = PathBuf::from(&e.path);
        if !dir.is_dir() { continue; }
        let mut sc = sidecar_of_entry(&dir, &e)?;
        if itself && (sc.source.is_some() || sc.no_page) { continue; }
        sc.source = match &l.source {
            Some(s) if s.site == "gamebanana" && s.mod_id > 0 => Some(ModSource { url: format!("https://gamebanana.com/mods/{}", s.mod_id), ..s.clone() }),
            Some(_) => return Err(Error::Invalid("That isn't a mod's page on GameBanana".into())),
            None => None,
        };
        sc.no_page = sc.source.is_none();
        write_sidecar(&dir, &sc)?;
        // what was known about an update was about the other page
        if e.source.as_ref().map(|s| s.mod_id) != sc.source.as_ref().map(|s| s.mod_id) { e.update_available = false; }
        e.source = sc.source.clone();
        e.no_page = sc.no_page;
        save_row(db, &e)?;
        out.push(e);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::tests::{by_name, Tree};

    fn page(id: u64) -> Option<ModSource> { Some(ModSource { site: "gamebanana".into(), mod_id: id, url: "https://elsewhere.example/x".into(), submitter: Some("waveee".into()), ..Default::default() }) }

    #[test]
    fn a_page_is_set_and_taken_away_and_not_found_again_by_itself() {
        let t = Tree::new("pages");
        let db = t.db();
        let dir = t.add("Ellen Joe/Maid");
        t.add("Ellen Joe/Bunny");
        let list = scan(&db, "zzz").unwrap();
        let (id, other) = (by_name(&list, "Maid").id.clone(), by_name(&list, "Bunny").id.clone());
        let set = |source: Option<ModSource>, itself: bool| set_pages(&db.lock().unwrap(), "zzz", &[PageLink { id: id.clone(), source }], itself).unwrap();
        let now = || by_name(&scan(&db, "zzz").unwrap(), "Maid").clone();

        let made = set(page(598874), true);
        assert_eq!((made.len(), now().source.unwrap().url.as_str()), (1, "https://gamebanana.com/mods/598874"));
        assert_eq!(now().source.unwrap().submitter.as_deref(), Some("waveee"));
        assert!(set(page(5), true).is_empty(), "it has a page by now");

        mark_updates(&db.lock().unwrap(), "zzz", std::slice::from_ref(&id)).unwrap();
        let undone = set(None, false);
        assert!(undone[0].source.is_none() && undone[0].no_page && !undone[0].update_available);
        SIDECARS.lock().unwrap().retain(|p, _| !p.starts_with(&t.root));
        assert!(now().no_page && read_sidecar(&dir).unwrap().no_page, "kept in the mod's own folder");
        assert!(set(page(598874), true).is_empty() && now().source.is_none(), "the player took it away");

        // the player's own yes counts, and with it the mark goes
        assert_eq!(set(page(598874), false)[0].source.as_ref().unwrap().mod_id, 598874);
        assert!(!now().no_page);
        let odd = PageLink { id: other, source: Some(ModSource { site: "elsewhere".into(), mod_id: 3, ..Default::default() }) };
        assert!(set_pages(&db.lock().unwrap(), "zzz", &[odd], false).is_err());
        assert!(set_pages(&db.lock().unwrap(), "zzz", &[PageLink { id: "gone".into(), source: None }], false).unwrap().is_empty());
    }
}
