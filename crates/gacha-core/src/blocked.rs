//! GameBanana mods gachamod doesn't have, for anyone and with no setting that brings them back. The window never shows them
//! (src/lib/blockedMods.ts, the same list and rule), and nothing here downloads them, whichever way the request came: a link, a
//! shared .gmod file, another manager's presets. Owner: BROWSE area.
use crate::error::{Error, Result};
use crate::queue::QueueRequest;

const BLOCKED: &[u64] = &[756968, 759425, 760666, 761321, 761592, 761928];
/// Every mod for adults of these characters: game and name.
const NO_ADULT: &[(&str, &str)] = &[("sp", "alf")];

/// A download of one of them. A file from this PC is the player's own.
pub fn is(req: &QueueRequest) -> bool {
    if req.gb_mod_id == 0 || req.local_path.is_some() { return false; }
    let named = |s: &Option<String>, who: &str| s.as_deref().is_some_and(|s| s.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| w == who));
    BLOCKED.contains(&req.gb_mod_id)
        || (req.meta.nsfw && NO_ADULT.iter().any(|(game, who)| req.game == *game && [&req.meta.character, &req.meta.category, &req.meta.name].iter().any(|s| named(s, who))))
}

/// An error for one of them.
pub fn refuse(req: &QueueRequest) -> Result<()> {
    if is(req) { Err(Error::Invalid("gachamod doesn't have this mod.".into())) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::install::InstallMeta;

    /// The window's list and this one say the same.
    #[test]
    fn both_lists_are_one() {
        let ts = include_str!("../../../src/lib/blockedMods.ts");
        let list = ts.split("new Set([").nth(1).and_then(|s| s.split(']').next()).unwrap();
        let ids: Vec<u64> = list.split(',').filter_map(|s| s.trim().parse().ok()).collect();
        assert_eq!(ids, BLOCKED);
    }

    #[test]
    fn what_is_refused() {
        let req = |id: u64, game: &str, character: &str, nsfw: bool| QueueRequest { game: game.into(), gb_mod_id: id, meta: InstallMeta { character: Some(character.into()), nsfw, ..Default::default() }, ..Default::default() };
        assert!(refuse(&req(BLOCKED[0], "sp", "", false)).is_err());
        assert!(is(&req(5, "sp", "Alf", true)));
        assert!(!is(&req(5, "sp", "Alf", false)) && !is(&req(5, "sp", "Munin", true)) && !is(&req(5, "zzz", "Alf", true)) && !is(&req(5, "sp", "Alfred", true)));
        assert!(!is(&QueueRequest { local_path: Some("C:/a.zip".into()), ..req(BLOCKED[0], "sp", "Alf", true) }));
    }
}
