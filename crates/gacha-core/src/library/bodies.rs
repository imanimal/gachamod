//! Whose body a mod dresses. A character wears one skin, so of two mods that replace the same body only one can show,
//! also when they have no hash in common (a mod from before a game update and one from after it). A mod without a body
//! (hair, a face, a weapon) goes along with a skin, and so does one for another form that is there at the same time or in
//! turn (Sunbringer's Lindverne and Dracaene, Firefly's SAM).
//!
//! The usual look and each official outfit are bodies of their own: the game shows the one the player picked there, and
//! each keeps the mod that is on for it. Until 2026-12-27 they counted as one, so of a mod whose author put the two looks
//! into two files only one worked ("they dont work on the default skin but on their skinned variants theyre flawless").
//!
//! `data/characters/body-hashes.json` has the hashes, by character and form, from the names mods give their sections
//! (work/build/mod-corpus/bodies.py; the forms are listed by hand in forms.json there).

use super::*;
use std::collections::BTreeSet;

const DATA: &str = include_str!("../../data/characters/body-hashes.json");

/// The form a character is in when they walk around, in the usual outfit.
const USUAL: &str = "";
/// Before an official outfit's id: the same in that outfit.
const OUTFIT: &str = "outfit/";

#[derive(Default, Deserialize)]
struct File { games: HashMap<String, HashMap<String, HashMap<String, String>>> }

/// By character (`norm`): hash -> form.
type Table = HashMap<String, HashMap<String, String>>;
static TABLES: crate::patches::Tables<Table> = crate::patches::Tables::new();

fn table(game: &str) -> &'static Table {
    TABLES.get(game, || {
        let mut f: File = serde_json::from_str(DATA).unwrap_or_default();
        let steps: Vec<(&str, &str)> = crate::fixes::became(game).collect();
        // the ones that came after this version last, in the place of what was known of them
        let newer = crate::remote_characters::newer(game).map(|g| g.bodies).unwrap_or_default().into_iter().map(|(who, forms)| (who, forms.into_iter().collect()));
        f.games.remove(game).unwrap_or_default().into_iter().chain(newer).map(|(who, forms): (String, HashMap<String, String>)| {
            let look = |h: &str, form: &str| if form == USUAL { crate::outfits::outfit_with(game, &who, h).map_or_else(String::new, |o| format!("{OUTFIT}{o}")) } else { form.to_string() };
            let mut of: HashMap<String, String> = forms.into_iter().flat_map(|(form, l)| l.split_whitespace().map(|h| (h.to_string(), look(h, &form))).collect::<Vec<_>>()).collect();
            // a hash an update replaced is the same body, also when the update came after the table
            for _ in 0..8 {
                let more: Vec<(String, String)> = steps.iter().filter(|(_, new)| !of.contains_key(*new)).filter_map(|(old, new)| Some((new.to_string(), of.get(*old)?.clone()))).collect();
                if more.is_empty() { break; }
                of.extend(more);
            }
            (crate::aliases::norm(&who), of)
        }).collect()
    })
}

/// Make the tables again, and what was said of each mod by them.
pub(crate) fn forget() {
    TABLES.forget();
    if let Ok(mut l) = SEEN.lock() { *l = None; }
}

/// The bodies a mod of `character` draws, by form, and whether that is only a guess. None when nobody's mods say what
/// this character's body is.
fn dressed(game: &str, character: &str, facts: &QuickFacts) -> Option<(BTreeSet<&'static str>, bool)> {
    let bodies = table(game).get(&crate::aliases::norm(character))?;
    // one index buffer has the whole character in Genshin: its first piece is the hair
    let whole = matches!(game, "gi" | "hi3");
    let mut out = BTreeSet::new();
    let mut strange = HashSet::new();
    for (hash, first) in &facts.draws {
        match bodies.get(hash) {
            Some(_) if whole && first == "0" => {}
            Some(form) => { out.insert(form.as_str()); }
            None if crate::live::knows_part(game, character, hash) => {}
            None => { strange.insert(hash.as_str()); }
        }
    }
    // several meshes, none of which anyone knows: a new outfit, or a new version of the game
    let guess = out.is_empty() && strange.len() >= 2 && !facts.draws.iter().any(|(h, _)| !strange.contains(h.as_str()));
    if guess { out.insert(USUAL); }
    Some((out, guess))
}

/// Whether two mods dress the same body: yes, no (each dresses another form), or None when one has no body, or it isn't
/// known, so their parts have to say.
pub(super) fn same_body(a: (&ModEntry, &QuickFacts), b: (&ModEntry, &QuickFacts)) -> Option<bool> {
    let who = a.0.character.as_deref().filter(|c| b.0.character.as_deref().is_some_and(|d| crate::aliases::norm(c) == crate::aliases::norm(d)))?;
    if a.0.game != b.0.game { return None; }
    let ((x, guess_x), (y, guess_y)) = (dressed(&a.0.game, who, a.1)?, dressed(&b.0.game, who, b.1)?);
    if x.is_empty() || y.is_empty() { return None; }
    // meshes nobody knows that both have: how many they share says more than the guess (a bottom and the outfit it is from)
    if (guess_x || guess_y) && a.1.draws.iter().any(|(h, _)| b.1.draws.iter().any(|(o, _)| o == h)) { return None; }
    Some(!x.is_disjoint(&y))
}

/// Two mods for different looks of one character, the usual one and an official outfit: the game shows one of them at a time, so what
/// both have (the hair, the face, a key) is no conflict. The card, the mod's details, Problems and the keys all go by this. Other forms can
/// be there at the same time (`same_body`).
pub(crate) fn never_together(a: &ModEntry, b: &ModEntry) -> bool {
    // the looks of one mod, each in a file of its own, by the same author
    let page = |m: &ModEntry| m.source.as_ref().map(|s| s.mod_id).filter(|id| *id > 0);
    if page(a).is_some() && page(a) == page(b) && a.outfit != b.outfit { return true; }
    let looks = |m: &ModEntry| bodies_of(m).filter(|l| !l.is_empty() && l.iter().all(|f| *f == USUAL || f.starts_with(OUTFIT)));
    let (Some(x), Some(y)) = (looks(a), looks(b)) else { return false };
    x.is_disjoint(&y) && same_body((a, &ini::quick_facts(Path::new(&a.path))), (b, &ini::quick_facts(Path::new(&b.path)))) == Some(false)
}

/// Two mods that change the same things and are no conflict: a sub-mod is made to go over its mod.
pub(crate) fn fit_together(a: &ModEntry, b: &ModEntry) -> bool { a.root() == b.root() || never_together(a, b) }

/// A mod for official outfits of its character and nothing else.
pub(crate) fn for_outfit(m: &ModEntry) -> bool { bodies_of(m).is_some_and(|b| !b.is_empty() && b.iter().all(|f| f.starts_with(OUTFIT))) }

/// A mod for another form of its character or for an official outfit, and not for how they usually walk around: it stands
/// beside the character's skins.
pub(crate) fn another_form(m: &ModEntry) -> bool { bodies_of(m).is_some_and(|b| !b.is_empty() && !b.contains(USUAL)) }

/// A mod that dresses the character as they walk around: one of their skins.
pub(crate) fn a_skin(m: &ModEntry) -> bool { bodies_of(m).is_some_and(|b| b.contains(USUAL)) }

/// By mod folder and character, as the folder was last read: every scan asks this about every mod, and has just read them.
static SEEN: Mutex<Option<HashMap<(String, String), Option<BTreeSet<&'static str>>>>> = Mutex::new(None);

fn seen_key(m: &ModEntry) -> Option<(String, String)> { Some((m.path.to_lowercase().replace('\\', "/"), m.character.as_deref().map(crate::aliases::norm)?)) }

/// A mod's folder was just read (library.rs `build_entry`).
pub(super) fn note(m: &ModEntry, facts: &QuickFacts) {
    let (Some(key), Some(who)) = (seen_key(m), m.character.as_deref()) else { return };
    let bodies = dressed(&m.game, who, facts).map(|d| d.0);
    if let Ok(mut l) = SEEN.lock() { l.get_or_insert_default().insert(key, bodies); }
}

fn bodies_of(m: &ModEntry) -> Option<BTreeSet<&'static str>> {
    let key = seen_key(m)?;
    if let Some(b) = SEEN.lock().ok().and_then(|l| l.as_ref()?.get(&key).cloned()) { return b; }
    note(m, &ini::quick_facts(Path::new(&m.path)));
    SEEN.lock().ok()?.as_ref()?.get(&key).cloned()?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draws(l: &[&str]) -> QuickFacts { QuickFacts { active: l.iter().map(|s| s.to_string()).collect(), draws: l.iter().map(|s| (s.to_string(), String::new())).collect(), ..Default::default() } }
    fn of(character: &str) -> ModEntry { ModEntry { game: "zzz".into(), character: Some(character.into()), ..Default::default() } }
    fn same(character: &str, a: &[&str], b: &[&str]) -> Option<bool> { let m = of(character); same_body((&m, &draws(a)), (&m, &draws(b))) }

    // as the owner's mods draw them
    const GOTHIC: &[&str] = &["cd609d98", "c4eb6168", "14602a61", "39944f20", "1b843cb1", "7232ac6f", "28f8090e"];
    const NEW: &[&str] = &["ef4a8bb6", "e7122fe8", "c4eb6168", "cd609d98"];
    const SUMMER: &[&str] = &["5b569848", "723bccec", "4108c0da", "3060793b"];

    #[test]
    fn two_skins_for_one_look_are_the_same_body() {
        assert_eq!(same("Vivian Banshee", GOTHIC, NEW), Some(true), "one with weapons and a face, one without");
        assert_eq!(same("Vivian Banshee", GOTHIC, SUMMER), Some(false), "each look keeps its own");
        assert_eq!(same("Vivian Banshee", SUMMER, &["723bccec", "3060793b"]), Some(true), "two for the same official outfit");
        let both = [GOTHIC, SUMMER].concat();
        assert_eq!((same("Vivian Banshee", &both, GOTHIC), same("Vivian Banshee", &both, SUMMER)), (Some(true), Some(true)), "one file with both looks");
        assert_eq!(same("Vivian", NEW, SUMMER), None, "a name nobody knows says nothing");
        // meshes nobody knows: a new outfit
        assert_eq!(same("Vivian Banshee", NEW, &["aaaa0001", "aaaa0002"]), Some(true));
        assert_eq!(same("Vivian Banshee", &["aaaa0001", "aaaa0002", "aaaa0003", "aaaa0004", "aaaa0005"], &["aaaa0001", "aaaa0002"]), None, "a piece of an outfit nobody knows");
    }

    /// The owner's two: the author has the usual look and the outfit in files of their own.
    #[test]
    fn the_two_halves_of_a_combo_go_together() {
        assert_eq!(same("Yuzuha Ukinami", &["0db66603", "5144c409", "73757570", "507384ea"], &["523cf99d", "b298482d", "a8de520e", "507384ea"]), Some(false));
        assert_eq!(same("Ye Shunguang", &["79c7949c", "c209c22b", "4a178546", "999bff94"], &["b827643b", "8e7f72d5", "bafd232d", "4df52aae", "999bff94"]), Some(false));
    }

    #[test]
    fn hair_a_weapon_and_other_forms_go_along() {
        assert_eq!(same("Vivian Banshee", GOTHIC, &["1b843cb1", "7232ac6f"]), None);
        assert_eq!(same("Vivian Banshee", GOTHIC, &["39944f20"]), None);
        assert_eq!(same("Vivian Banshee", GOTHIC, &["aaaa0001"]), None, "one mesh nobody knows is no outfit");
        let (eldreda, lindverne, dracaene) = (&["72328ad0", "31c1e79c"][..], &["8688f9f0", "66e6b18b", "c0975bbf"][..], &["2a724faf", "8242fef3"][..]);
        assert_eq!(same("Sunbringer", eldreda, lindverne), Some(false));
        assert_eq!(same("Sunbringer", eldreda, dracaene), Some(false));
        assert_eq!(same("Sunbringer", lindverne, dracaene), Some(false));
        // one that dresses two of them can't show next to either
        let two = &["72328ad0", "0781b6ee", "8688f9f0"][..];
        assert_eq!((same("Sunbringer", two, eldreda), same("Sunbringer", two, lindverne), same("Sunbringer", two, dracaene)), (Some(true), Some(true), Some(false)));
    }

    #[test]
    fn every_form_is_somebodys() {
        for (game, who, form) in [("zzz", "Sunbringer", "lindv"), ("zzz", "Sunbringer", "drac"), ("hsr", "Firefly", "sam"), ("ww", "Cartethyia", "2f1d7ffd"), ("gi", "Hu Tao", "ghost")] {
            assert!(table(game)[&crate::aliases::norm(who)].values().any(|f| f == form), "{who} {form}");
        }
        for g in serde_json::from_str::<File>(DATA).unwrap().games.into_keys() { let chars = table(&g); assert!(chars.len() > 30 && chars.values().filter(|c| c.values().any(|f| f.is_empty() || f.starts_with(OUTFIT))).count() * 10 > chars.len() * 9, "{g}"); }
    }
}
