//! split.rs: Jane's hair and arms, Belle's outfits, Dialyn's body. Owner: FIXES area.

use super::super::{check_mod, fix_dir, health_of, Check, Index, Who, DATA};
use super::*;
use crate::aliases::Matcher;
use crate::db::Db;
use crate::model::ModEntry;

/// Three vertices on hair bones and three on arm bones, and a triangle of each.
const HAIR: [u32; 2] = [2, 95];
const ARMS: [u32; 2] = [4, 60];
fn blend(bones: &[[u32; 2]]) -> Vec<u8> {
    bones.iter().flat_map(|b| [0.75f32.to_bits(), 0.25f32.to_bits(), 0, 0, b[0], b[1], 0, 0]).flat_map(u32::to_le_bytes).collect()
}
fn ib(of: &[u32]) -> Vec<u8> { of.iter().flat_map(|i| i.to_le_bytes()).collect() }
fn numbers(b: &[u8]) -> Vec<u32> { (0..b.len() / 4).map(|i| word(b, i * 4)).collect() }

const OLD: [&str; 5] = ["8721477f", "acec29f8", "2d06e785", "9268a5af", "33780"];
const NOW: [&str; 5] = ["e42171df", "fa617c9a", "74bc0b7f", "3275b812", "33780"];
/// The hair part as mods from before 2.5 write it, with a coat that a key takes off and the lines of switching in game.
fn ini([blend, texcoord, draw, ib, second]: [&str; 5]) -> String {
    format!("[KeyCoat]\nkey = c\n$coat = 0,1\n\n[TextureOverrideHairBlend]\nhash = {blend}\nhandling = skip\nvb2 = ResourceHairBlend\nif DRAW_TYPE == 1\n\tvb0 = ResourceHairPosition\n\tdraw = 6,0\nendif\n\n\
        [TextureOverrideHairTexcoord]\nhash = {texcoord}\nvb1 = ResourceHairTexcoord\n\n[TextureOverrideHairRaise]\nhash = {draw}\n\n\
        [TextureOverrideHairIB]\nhash = {ib}\nhandling = skip\n\n\
        [TextureOverrideHairA]\nhash = {ib}\nmatch_first_index = 0\n; gachamod:begin\nif $\\gachamod\\live\\g1 == 2\nrun = CommandListHairA\nendif\n; gachamod:end\n\n\
        [TextureOverrideHairB]\nhash = {ib}\nmatch_first_index = {second}\nib = ResourceHairBIB\ndrawindexed = auto\n\n\
        [CommandListHairA]\nib = ResourceHairAIB\ndrawindexed = 3, 0, 0\nif $coat == 0\n\tdrawindexed = 3, 3, 0\nendif\n\n\
        [ResourceHairBlend]\ntype = Buffer\nstride = 32\nfilename = HairBlend.buf\n[ResourceHairPosition]\ntype = Buffer\nstride = 40\nfilename = HairPosition.buf\n\
        [ResourceHairTexcoord]\ntype = Buffer\nstride = 24\nfilename = HairTexcoord.buf\n[ResourceHairAIB]\ntype = Buffer\nformat = DXGI_FORMAT_R32_UINT\nfilename = \"Hair A.ib\"\n\
        [ResourceHairBIB]\ntype = Buffer\nformat = DXGI_FORMAT_R32_UINT\nfilename = HairB.ib\n")
}

struct Mod { root: std::path::PathBuf, m: ModEntry, mt: Matcher }
impl Mod {
    fn new(files: &[(&str, &[u8])]) -> Mod {
        let root = std::env::temp_dir().join(format!("gachamod-split-{}", crate::library::new_id()));
        let folder = root.join("mod");
        std::fs::create_dir_all(&folder).unwrap();
        for (name, bytes) in files { std::fs::write(folder.join(name), bytes).unwrap(); }
        let m = ModEntry { id: "x".into(), name: "Rhythm".into(), path: folder.to_string_lossy().into(), character: Some("Jane Doe".into()), ..Default::default() };
        Mod { root, m, mt: Matcher::new("zzz", &["Jane Doe".to_string()]) }
    }
    fn jane(ini: &str, blend: &[u8]) -> Mod {
        Mod::new(&[("mod.ini", ini.as_bytes()), ("HairBlend.buf", blend), ("Hair A.ib", &ib(&[0, 1, 2, 3, 4, 5])), ("HairB.ib", &ib(&[2, 1, 0]))])
    }
    fn check(&self) -> Check { check_mod(Index::get("zzz").unwrap(), &self.m, &mut Who::new(&self.mt)) }
    fn says(&self) -> Option<(String, bool, Vec<String>)> {
        health_of(Index::get("zzz").unwrap(), &self.m, &self.check(), false, &HashMap::new()).map(|h| (h.status, h.needs_author, h.reasons))
    }
    fn read(&self, name: &str) -> Vec<u8> { std::fs::read(Path::new(&self.m.path).join(name)).unwrap_or_else(|e| panic!("{name}: {e}")) }
    fn all(&self) -> BTreeMap<String, Vec<u8>> {
        std::fs::read_dir(&self.m.path).unwrap().map(|e| e.unwrap()).map(|e| (e.file_name().to_string_lossy().into_owned(), std::fs::read(e.path()).unwrap())).collect()
    }
}
impl Drop for Mod { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.root); } }

const WHY: &str = "Made for Jane Doe before game version 2.5. Hair and arms were split since then";
const STUCK: &str = "gachamod can't bring this mod to the new model, so it needs an update from the author";
fn mixed() -> Vec<u8> { blend(&[HAIR, HAIR, HAIR, ARMS, ARMS, ARMS]) }

#[test]
fn every_split_in_the_data_gives_each_old_bone_to_one_part() {
    let mut n = 0;
    for (g, text) in DATA {
        let raw: serde_json::Value = serde_json::from_str(text).unwrap();
        for r in raw["versions"].as_array().unwrap().iter().flat_map(|b| b["rules"].as_array().into_iter().flatten()).filter(|r| r["kind"] == "bones") {
            let s = Split::read(&r["split"]).unwrap_or_else(|| panic!("{g}.json: {} doesn't fit together", r["character"]));
            for f in &s.from {
                for hash in f.to.iter().flat_map(|t| t.bones.keys()).collect::<BTreeSet<_>>() {
                    assert!(hash == "*" || f.old.get(hash).is_some_and(|k| k == "blend"), "{g}.json: {hash} is no old blend of {}'s {}", r["character"], f.home);
                    // two bones only end as one where somebody guessed
                    for t in f.to.iter().filter(|t| !t.part.is_empty() && !t.table(hash).is_empty()) {
                        let guess = t.guess.get(hash).or_else(|| t.guess.get("*"));
                        let new: Vec<u32> = t.table(hash).iter().filter(|b| guess.is_none_or(|g| !g.contains(&b.0))).map(|b| b.1).collect();
                        assert_eq!(new.iter().collect::<HashSet<_>>().len(), new.len(), "{g}.json: the bones of {}'s {} from {hash}", r["character"], t.part);
                        assert!(guess.is_none_or(|g| g.iter().all(|b| t.table(hash).iter().any(|x| x.0 == *b))));
                    }
                }
            }
            n += 1;
        }
        assert_eq!(Index::get(g).unwrap().splits.len(), raw["versions"].as_array().unwrap().iter().flat_map(|b| b["rules"].as_array().into_iter().flatten()).filter(|r| r["kind"] == "bones").count());
    }
    assert!(n > 0);
}

#[test]
fn a_mod_from_before_the_split_gets_both_parts_and_undo_every_byte() {
    let before = ini(OLD);
    let j = Mod::jane(&before, &mixed());
    let was = j.all();
    assert_eq!(j.says(), Some(("broken".into(), false, vec![WHY.into()])));
    let db = Db::open(&j.root.join("gachamod.db")).unwrap();
    let idx = Index::get("zzz").unwrap();
    let b = fix_dir(&db, "zzz", &j.m, &j.check(), idx).unwrap().expect("a backup");
    assert_eq!(b.label, "Fixed Rhythm for the game update");
    let now = String::from_utf8(j.read("mod.ini")).unwrap();
    let has = |lines: &str| assert!(now.contains(lines), "no\n{lines}\nin\n{now}");
    has("[TextureOverrideHairBlend]\n; hash = 8721477f (before 2.5 with its bones, changed by gachamod)\nhash = e42171df\nhandling = skip\nvb2 = ResourceHairBlend_Hair\n");
    has("; Arms: a part of its own since 2.5 (changed by gachamod)\n[TextureOverrideHairBlend_Arms]\nhash = d06a9206\nhandling = skip\nvb2 = ResourceHairBlend_Arms\nif DRAW_TYPE == 1\n\tvb0 = ResourceHairPosition\n\tdraw = 6,0\nendif\n");
    has("[TextureOverrideHairTexcoord_Arms]\nhash = 6d482e21\nvb1 = ResourceHairTexcoord\n");
    has("[TextureOverrideHairRaise]\n; hash = 2d06e785 (before 2.5 with its bones, changed by gachamod)\nhash = 74bc0b7f\noverride_vertex_count = 6\noverride_byte_stride = 40\n");
    has("[TextureOverrideHairRaise_Arms]\nhash = 2b5dc947\noverride_vertex_count = 6\noverride_byte_stride = 40\n");
    has("[TextureOverrideHairIB_Arms]\nhash = 294a319a\nhandling = skip\n");
    has("match_first_index = 0\n; gachamod:begin\nif $\\gachamod\\live\\g1 == 2\nrun = CommandListHairA_Hair\nendif\n; gachamod:end\n");
    has("[TextureOverrideHairA_Arms]\nhash = 294a319a\nmatch_first_index = 0\n; gachamod:begin\nif $\\gachamod\\live\\g1 == 2\nrun = CommandListHairA_Arms\nendif\n; gachamod:end\n");
    has("; match_first_index = 33780 (changed by gachamod)\nmatch_first_index = 16986\nib = ResourceHairBIB\n");
    assert!(!now.contains("[TextureOverrideHairB_Arms]"), "the second range has nothing of the arms");
    has("[CommandListHairA_Arms]\nib = ResourceHairAIB_Arms\ndrawindexed = 3, 0, 0\nif $coat == 0\n\tdrawindexed = 3, 3, 0\nendif\n");
    has("[ResourceHairAIB_Arms]\ntype = Buffer\nformat = DXGI_FORMAT_R32_UINT\nfilename = \"Hair A_Arms.ib\"\n");
    assert_eq!(numbers(&j.read("Hair A_Hair.ib")), [0, 1, 2, 0, 0, 0]);
    assert_eq!(numbers(&j.read("Hair A_Arms.ib")), [0, 0, 0, 3, 4, 5]);
    // bone 95 of the old part is 35 of the hair, 4 and 60 are 0 and 28 of the arms, and the weights stay
    assert_eq!(j.read("HairBlend_Hair.buf")[..BLEND], blend(&[[2, 35]])[..]);
    let arms = j.read("HairBlend_Arms.buf");
    assert_eq!(numbers(&arms[3 * BLEND..3 * BLEND + 24]), numbers(&blend(&[[0, 28]])[..24]));
    assert!(j.all().keys().eq(["Hair A.ib", "Hair A_Arms.ib", "Hair A_Hair.ib", "HairB.ib", "HairBlend.buf", "HairBlend_Arms.buf", "HairBlend_Hair.buf", "mod.ini"]));
    assert_eq!((j.read("HairBlend.buf"), j.read("Hair A.ib")), (was["HairBlend.buf"].clone(), was["Hair A.ib"].clone()), "the author's own files stay");
    assert_eq!(j.says(), None);
    crate::backups::restore(&db, &b.id).unwrap();
    assert!(j.all() == was, "every byte and no file more");
}

/// What gachamod did until now: the new hashes, and nothing for the bones.
#[test]
fn a_mod_with_only_its_hashes_changed_is_taken_apart_too() {
    let moved = ini(NOW).replace("hash = e42171df", "; hash = 8721477f (before 2.5, changed by gachamod)\nhash = e42171df");
    let j = Mod::jane(&moved, &mixed());
    assert_eq!(j.says().unwrap().2, [WHY, "An earlier gachamod fix changed only the hashes, so parts of this mod hang in the wrong place or are missing"]);
    let db = Db::open(&j.root.join("gachamod.db")).unwrap();
    fix_dir(&db, "zzz", &j.m, &j.check(), Index::get("zzz").unwrap()).unwrap().expect("a backup");
    assert!(String::from_utf8(j.read("mod.ini")).unwrap().contains("vb2 = ResourceHairBlend_Arms") && j.says().is_none());
    // by another fixer, and with the range right as well: the bones tell
    for second in ["33780", "16986"] {
        let j = Mod::jane(&ini([NOW[0], NOW[1], NOW[2], NOW[3], second]), &mixed());
        assert_eq!(j.says().unwrap().2, [WHY], "{second}");
    }
}

#[test]
fn a_mod_for_the_new_parts_is_left_alone() {
    // new hair only, with the bones it has now
    let j = Mod::jane(&ini([NOW[0], NOW[1], NOW[2], NOW[3], "16986"]), &blend(&[[2, 35], [2, 35], [2, 68], [0, 1], [0, 1], [0, 1]]));
    assert_eq!(j.says(), None);
    // hair and arms
    let j = Mod::jane(&format!("{}\n[TextureOverrideHandsBlend]\nhash = d06a9206\nvb2 = ResourceHandsBlend\n", ini([NOW[0], NOW[1], NOW[2], NOW[3], "16986"])), &mixed());
    assert_eq!(j.says(), None);
}

#[test]
fn what_does_not_fit_stays_as_it_is() {
    let hangs_on_both = blend(&[HAIR, HAIR, [95, 60], ARMS, ARMS, ARMS]);
    let unknown_bone = blend(&[HAIR, HAIR, [95, 200], ARMS, ARMS, ARMS]);
    let too_short = blend(&[HAIR, HAIR, HAIR, ARMS]);
    let old = ini(OLD);
    for (what, ini, blend) in [
        ("a triangle on both", old.clone(), hangs_on_both), ("a bone nobody knows", old.clone(), unknown_bone), ("fewer vertices", old.clone(), too_short),
        ("counted from another vertex", old.replace("drawindexed = 3, 3, 0", "drawindexed = 3, 3, 9"), mixed()),
        ("filled while the game runs", old.replace("[KeyCoat]", "[Present]\nResourceHairAIB = copy ResourceOther\n[KeyCoat]"), mixed()),
        ("the game's own triangles", old.replace("ib = ", "; ib = "), mixed()),
    ] {
        let j = Mod::jane(&ini, &blend);
        let was = j.all();
        assert_eq!(j.says(), Some(("unfixable".into(), true, vec![WHY.into(), STUCK.into()])), "{what}");
        let db = Db::open(&j.root.join("gachamod.db")).unwrap();
        assert!(fix_dir(&db, "zzz", &j.m, &j.check(), Index::get("zzz").unwrap()).unwrap().is_none() && j.all() == was, "{what}");
    }
}

#[test]
fn old_copies_that_load_too_are_turned_off_with_it() {
    let main = ini(OLD);
    let j = Mod::jane(&main, &mixed());
    let folder = Path::new(&j.m.path).to_path_buf();
    for name in ["BACKUP_1755975706.mod.ini", "RABBITFXBACKUP_mod.ini"] { std::fs::write(folder.join(name), &main).unwrap(); }
    let was = j.all();
    assert_eq!(j.says().unwrap().2, [WHY, "Old copies of the mod's .ini load too, so parts get drawn twice. The fix turns them off"]);
    let db = Db::open(&j.root.join("gachamod.db")).unwrap();
    let b = fix_dir(&db, "zzz", &j.m, &j.check(), Index::get("zzz").unwrap()).unwrap().expect("a backup");
    assert_eq!(crate::ini::mod_inis(&folder).into_iter().map(|(_, rel)| rel).collect::<Vec<_>>(), ["mod.ini"]);
    assert_eq!((j.read("DISABLED_BACKUP_1755975706.mod.ini"), j.says()), (main.into_bytes(), None));
    crate::backups::restore(&db, &b.id).unwrap();
    assert!(j.all() == was);
}

/// Some tools put both ranges into one index buffer. Only what the second one draws has to be hair.
#[test]
fn two_ranges_in_one_index_buffer_come_apart_too() {
    let one = |draw: &str| ini(OLD).replace("ib = ResourceHairBIB\ndrawindexed = auto", &format!("ib = ResourceHairAIB\ndrawindexed = {draw}"));
    let j = Mod::jane(&one("3, 0, 0"), &mixed());
    let db = Db::open(&j.root.join("gachamod.db")).unwrap();
    fix_dir(&db, "zzz", &j.m, &j.check(), Index::get("zzz").unwrap()).unwrap().expect("a backup");
    assert!(String::from_utf8(j.read("mod.ini")).unwrap().contains("match_first_index = 16986\nib = ResourceHairAIB_Hair\ndrawindexed = 3, 0, 0\n") && j.says().is_none());
    for draw in ["3, 3, 0", "auto"] { assert_eq!(Mod::jane(&one(draw), &mixed()).says().unwrap().2, [WHY, STUCK], "{draw}"); }
}

/// No mesh of its own: the old range had the arms in it, so what it does goes to both.
#[test]
fn a_mod_that_only_paints_the_part_paints_both() {
    let j = Mod::new(&[("mod.ini", b"[TextureOverrideHairA]\nhash = 9268a5af\nmatch_first_index = 0\nps-t3 = ResourcePaint\n[TextureOverrideHairB]\nhash = 9268a5af\nmatch_first_index = 33780\nps-t3 = ResourcePaint\n")]);
    let db = Db::open(&j.root.join("gachamod.db")).unwrap();
    fix_dir(&db, "zzz", &j.m, &j.check(), Index::get("zzz").unwrap()).unwrap().expect("a backup");
    assert_eq!(String::from_utf8(j.read("mod.ini")).unwrap(), "[TextureOverrideHairA]\n; hash = 9268a5af (before 2.5 with its bones, changed by gachamod)\nhash = 3275b812\nmatch_first_index = 0\nps-t3 = ResourcePaint\n\n\
        ; Arms: a part of its own since 2.5 (changed by gachamod)\n[TextureOverrideHairA_Arms]\nhash = 294a319a\nmatch_first_index = 0\nps-t3 = ResourcePaint\n\
        [TextureOverrideHairB]\n; hash = 9268a5af (before 2.5 with its bones, changed by gachamod)\nhash = 3275b812\n; match_first_index = 33780 (changed by gachamod)\nmatch_first_index = 16986\nps-t3 = ResourcePaint\n");
    assert_eq!(j.says(), None);
}

// ── Belle's summer outfit (3.0): new numbers, and pieces that moved ──

const BODY: [&str; 5] = ["43ed3c22", "4f3ddd5c", "537d9b9b", "f5e62ded", "2ceb44ef"];
const LOCKS: [&str; 5] = ["ea055cac", "8823a09a", "f0740488", "af566e38", "ff8f2723"];
const HAT: [&str; 5] = ["93f38bdd", "b7061769", "c6b1cd55", "a8b3bbab", "bd2cf1bc"];
/// One part with its four sections and buffers. `draws`: the lines of its one range.
fn part(name: &str, [ib, blend, position, texcoord, draw]: [&str; 5], vertices: usize, draws: &str) -> String {
    format!("[TextureOverride{name}Position]\nhash = {position}\nhandling = skip\nvb0 = Resource{name}Position\nvb2 = Resource{name}Blend\ndraw = {vertices}, 0\n\
        [TextureOverride{name}Blend]\nhash = {blend}\n[TextureOverride{name}Texcoord]\nhash = {texcoord}\nvb1 = Resource{name}Texcoord\n\
        [TextureOverride{name}Raise]\nhash = {draw}\noverride_byte_stride = 40\noverride_vertex_count = {vertices}\n\
        [TextureOverride{name}IB]\nhash = {ib}\nmatch_first_index = 0\nhandling = skip\nib = Resource{name}IB\nps-t3 = Resource{name}Paint\n{draws}\
        [Resource{name}Position]\nstride = 40\nfilename = {name}Position.buf\n[Resource{name}Blend]\nstride = 32\nfilename = {name}Blend.buf\n\
        [Resource{name}Texcoord]\nstride = 20\nfilename = {name}Texcoord.buf\n[Resource{name}IB]\nformat = DXGI_FORMAT_R32_UINT\nfilename = {name}.ib\n")
}
fn on(bone: u32) -> [[u32; 2]; 3] { [[bone, bone]; 3] }
/// The files of a part: every vertex has its own number in its position and texcoord.
fn files(name: &str, tag: u8, bones: &[[u32; 2]], index: &[u32]) -> Vec<(String, Vec<u8>)> {
    let each = |size: usize| (0..bones.len()).flat_map(|v| vec![tag + v as u8; size]).collect::<Vec<u8>>();
    vec![(format!("{name}Position.buf"), each(POSITION)), (format!("{name}Texcoord.buf"), each(20)), (format!("{name}Blend.buf"), blend(bones)), (format!("{name}.ib"), ib(index))]
}
fn of(who: &str, ini: String, more: Vec<(String, Vec<u8>)>) -> Mod {
    let all: Vec<(&str, &[u8])> = std::iter::once(("mod.ini", ini.as_bytes())).chain(more.iter().map(|(n, b)| (n.as_str(), b.as_slice()))).collect();
    let mut j = Mod::new(&all);
    (j.m.character, j.mt) = (Some(who.into()), Matcher::new("zzz", &[who.to_string()]));
    j
}
fn belle(ini: String, more: Vec<(String, Vec<u8>)>) -> Mod { of("Belle", ini, more) }
fn fixed(j: &Mod) -> String {
    let db = Db::open(&j.root.join("gachamod.db")).unwrap();
    let was = j.all();
    let b = fix_dir(&db, "zzz", &j.m, &j.check(), Index::get("zzz").unwrap()).unwrap().expect("a backup");
    let redo = crate::backups::restore(&db, &b.id).unwrap();
    assert!(j.all() == was, "Undo gives every byte back");
    crate::backups::restore(&db, &redo.id).unwrap();
    String::from_utf8(j.read("mod.ini")).unwrap()
}
const SUMMER: &str = "Made for Belle before game version 3.0. The summer outfit's bones have other numbers since then, and small parts moved";

#[test]
fn pieces_go_to_the_part_they_belong_to_now() {
    // the body: a triangle of its own (bone 0), one of the hair ornament (113), one the game draws itself now (121)
    let body = [on(0), on(113), on(121)].concat();
    let ini = part("Body", BODY, 9, "drawindexed = 3, 0, 0\nif $deco == 1\n\tdrawindexed = 3, 3, 0\nelse\n\tdrawindexed = 3, 6, 0\nendif\n")
        + &part("Hair", LOCKS, 3, "if $hair == 0\ndrawindexed = auto\nendif\nps-t9 = null\n") + &part("Hat", HAT, 3, "if $hat == 0\ndrawindexed = 3, 0, 0\nendif\n");
    let all = [files("Body", 10, &body, &[0, 1, 2, 3, 4, 5, 6, 7, 8]), files("Hair", 50, &on(24), &[0, 1, 2]), files("Hat", 90, &on(2), &[2, 1, 0])].concat();
    let j = belle(ini, all);
    let says = j.says().unwrap();
    assert_eq!((says.0.as_str(), says.1, says.2.first().map(String::as_str)), ("broken", false, Some(SUMMER)));
    let now = fixed(&j);
    let has = |lines: &str| assert!(now.contains(lines), "no\n{lines}\nin\n{now}");
    // the body keeps what is its own
    assert_eq!(numbers(&j.read("Body_Body.ib")), [0, 1, 2, 0, 0, 0, 0, 0, 0]);
    assert_eq!(word(&j.read("BodyBlend_Body.buf"), 16), 2, "bone 0 is 2 now");
    // the hair has the hat behind it, then the ornament, each under its own condition
    assert_eq!(numbers(&j.read("Hair_Hair.ib")), [0, 1, 2, 5, 4, 3, 6, 7, 8]);
    assert_eq!((0..9).map(|v| word(&j.read("HairBlend_Hair.buf"), v * BLEND + 16)).collect::<Vec<_>>(), [26, 26, 26, 2, 2, 2, 23, 23, 23]);
    assert_eq!((0..9).map(|v| j.read("HairPosition_Hair.buf")[v * POSITION]).collect::<Vec<_>>(), [50, 51, 52, 90, 91, 92, 13, 14, 15]);
    assert_eq!(j.read("HairTexcoord_Hair.buf").len(), 9 * 20);
    has("if $hair == 0\ndrawindexed = 3, 0, 0\nendif\n; pieces that belong to this part since 3.0 (changed by gachamod)\nif $hat == 0\n\tdrawindexed = 3, 3, 0\nendif\nif $deco == 1\n\tdrawindexed = 3, 6, 0\nendif\nps-t9 = null\n");
    has("vb0 = ResourceHairPosition_Hair\nvb2 = ResourceHairBlend_Hair\ndraw = 9,0\n".replace(",0", ", 0").as_str());
    has("hash = 898f40fc\noverride_byte_stride = 40\noverride_vertex_count = 9\n");
    assert_eq!(j.says(), None, "{now}");
}

/// Mods from 2025 bind each range's buffer in its own section and draw them all in one without a range.
#[test]
fn one_section_can_draw_for_every_range() {
    let split = |p: String, name: &str| p.replace("match_first_index = 0\nhandling = skip\n", "handling = skip\ndrawindexed = auto\n").replace(&format!("ib = Resource{name}IB\n"), "")
        .replace(&format!("[Resource{name}Position]"), &format!("[TextureOverride{name}A]\nhash = IBHASH\nmatch_first_index = 0\nib = Resource{name}IB\n[Resource{name}Position]"));
    let hair = split(part("Hair", LOCKS, 3, ""), "Hair").replace("IBHASH", LOCKS[0]);
    let ini = split(part("Hat", HAT, 3, ""), "Hat").replace("IBHASH", HAT[0]) + &hair;
    let j = belle(ini, [files("Hair", 50, &on(24), &[0, 1, 2]), files("Hat", 90, &on(2), &[0, 1, 2])].concat());
    let now = fixed(&j);
    assert!(now.contains("drawindexed = 3, 0, 0\n; pieces that belong to this part since 3.0 (changed by gachamod)\ndrawindexed = 3, 3, 0\n"), "{now}");
    assert_eq!((numbers(&j.read("Hair_Hair.ib")), j.says()), (vec![0, 1, 2, 3, 4, 5], None));
    // a hat that was taken off stays off
    let j = belle(split(part("Hat", HAT, 3, ""), "Hat").replace("IBHASH", HAT[0]).replace("ib = ResourceHatIB", "ib = null") + &hair, [files("Hair", 50, &on(24), &[0, 1, 2]), files("Hat", 90, &on(2), &[0, 1, 2])].concat());
    assert!(!fixed(&j).contains("pieces that belong") && j.says().is_none());
    // nothing draws it but the game
    let j = belle(hair.replace("drawindexed = auto\n", ""), files("Hair", 50, &on(24), &[0, 1, 2]));
    assert_eq!(j.says().unwrap().0, "unfixable");
}

#[test]
fn without_hair_of_its_own_the_game_draws_the_pieces() {
    let j = belle(part("Body", BODY, 6, "drawindexed = auto\n"), files("Body", 10, &[on(0), on(113)].concat(), &[0, 1, 2, 3, 4, 5]));
    let now = fixed(&j);
    assert!(!now.contains("pieces that belong") && now.contains("ib = ResourceBodyIB_Body\n") && now.contains("drawindexed = auto\n"));
    assert_eq!((numbers(&j.read("Body_Body.ib")), j.says()), (vec![0, 1, 2, 0, 0, 0], None));
}

/// Two updates gave the body new numbers, and gachamod had changed the first one's hash alone.
#[test]
fn the_first_hash_a_mod_had_says_which_numbers_it_has() {
    let old = part("Body", ["619c5c94", "b36f6834", "b95ddd01", "91cdde70", "051d5424"], 3, "drawindexed = 3, 0, 0\n");
    for (was, new) in [("; hash = 4f3ddd5c (before 3.0, changed by gachamod)\n", 10), ("; hash = 6af00597 (before 2.2, changed by gachamod)\n; hash = 4f3ddd5c (before 3.0, changed by gachamod)\n", 14)] {
        // switching in game leaves such comments at the end of a section
        let j = belle(old.replace("hash = b36f6834\n", &format!("hash = b36f6834\nmatch_priority = 0\n{was}\n\n; the texcoords\n")), files("Body", 10, &on(9), &[0, 1, 2]));
        let now = fixed(&j);
        assert_eq!(word(&j.read("BodyBlend_Body.buf"), 16), new, "{now}");
        assert!(now.contains("with its bones, changed by gachamod)") && j.says().is_none(), "{now}");
    }
    // a bone that somebody worked out is said, and a fix that rests on one never counts as checked
    let j = belle(part("Body", BODY, 3, "drawindexed = 3, 0, 0\n"), files("Body", 10, &on(117), &[0, 1, 2]));
    let h = health_of(Index::get("zzz").unwrap(), &j.m, &j.check(), false, &HashMap::new()).unwrap();
    assert_eq!((h.reviewed, h.reasons), (false, vec![SUMMER.to_string(), "Some small parts may still be off after the fix".into()]));
    // which of the two isn't said, and they differ
    let j = belle(old.replace("hash = b95ddd01", "hash = 537d9b9b"), files("Body", 10, &on(9), &[0, 1, 2]));
    assert_eq!(j.says().unwrap().0, "unfixable");
}

#[test]
fn the_games_own_hair_is_left_to_the_game() {
    let sun = ["aa9ffb85", "39ac6700", "71d2bf80", "a5e62ece", "992d149f"];
    let index: Vec<u32> = (0..13377).map(|i| i % 3305).collect();
    let own = |draws: &str, vertices: usize| belle(part("Hair", sun, vertices, draws), files("Hair", 0, &vec![[3, 4]; vertices], &index).into_iter().map(|(n, b)| (n, b)).collect());
    let j = own("drawindexed = 13377, 0, 0\n", 3305);
    assert_eq!(j.says().unwrap().2, ["Made for Belle before game version 3.0. The hair of the sunlight outfit hangs on other bones since then"]);
    let files = j.all().len();
    let now = fixed(&j);
    for gone in ["vb0 =", "vb1 =", "vb2 =", "ib =", "draw", "handling", "override_"] { assert!(!now.lines().any(|l| l.starts_with(gone)), "{gone}\n{now}"); }
    assert!(now.contains("hash = aa9ffb85\n; the game's own mesh, left to the game since 3.0 (changed by gachamod)\nmatch_first_index = 0\nps-t3 = ResourceHairPaint\n"), "{now}");
    assert_eq!((j.all().len(), j.says()), (files, None));
    // hair of the mod's own, and a key that takes it off
    for j in [own("drawindexed = 13377, 0, 0\n", 3306), own("if $hair == 0\ndrawindexed = 13377, 0, 0\nendif\n", 3305)] { assert_eq!(j.says().unwrap().0, "unfixable"); }
}

// ── Dialyn's body (2.5): the same bones in another order, and only the blend's hash says so ──

const DIALYN: [&str; 5] = ["af39a873", "6ff0e4ad", "ff36809b", "3f2079bc", "2e77bd1d"];
const ORDER: &str = "Made for Dialyn before game version 2.5. The body's bones have other numbers since then, so a leg and the fingers bend the wrong way";
fn dialyn(ini: String, bones: &[[u32; 2]]) -> Mod {
    let index: Vec<u32> = (0..bones.len() as u32).collect();
    of("Dialyn", ini, files("Body", 10, bones, &index))
}

#[test]
fn another_order_of_the_bones_changes_the_blend_and_nothing_else() {
    // three bones with a new number, one that kept its own
    let bones = [[54, 98], [98, 0], [113, 114]];
    let ini = part("Body", DIALYN, 3, "if $coat == 0\n\tdrawindexed = 3, 0, 0\nendif\n");
    let j = dialyn(ini.clone(), &bones);
    assert_eq!(j.says(), Some(("broken".into(), false, vec![ORDER.into()])));
    let h = health_of(Index::get("zzz").unwrap(), &j.m, &j.check(), false, &HashMap::new()).unwrap();
    assert!(!h.reviewed && !h.auto, "nobody has seen it in the game");
    let now = fixed(&j);
    let was = "; hash = 6ff0e4ad (before 2.5 with its bones, changed by gachamod)\nhash = 3d7e53cf\n";
    let copy = "[ResourceBodyBlend_Body]\nstride = 32\nfilename = BodyBlend_Body.buf\n";
    assert_eq!(now.replace(copy, "").replace("\n\n", "\n"), ini.replace("hash = 6ff0e4ad\n", was).replace("vb2 = ResourceBodyBlend\n", "vb2 = ResourceBodyBlend_Body\n"));
    assert!(now.contains(copy), "{now}");
    assert_eq!(j.read("BodyBlend_Body.buf"), blend(&[[62, 97], [97, 0], [114, 113]]));
    assert!(j.all().keys().eq(["Body.ib", "BodyBlend.buf", "BodyBlend_Body.buf", "BodyPosition.buf", "BodyTexcoord.buf", "mod.ini"]));
    assert_eq!(j.says(), None);

    // what gachamod did until now: the new hash alone
    let moved = ini.replace("hash = 6ff0e4ad\n", "; hash = 6ff0e4ad (before 2.5, changed by gachamod)\nhash = 3d7e53cf\n");
    let j = dialyn(moved, &bones);
    assert_eq!(j.says().unwrap().2, [ORDER, "An earlier gachamod fix changed only the hashes, so parts of this mod hang in the wrong place or are missing"]);
    fixed(&j);
    assert_eq!((j.read("BodyBlend_Body.buf"), j.says()), (blend(&[[62, 97], [97, 0], [114, 113]]), None));

    // the updated mods don't agree about these, the game's own body settled them
    let j = dialyn(ini, &[[18, 129], [132, 188], [189, 0]]);
    assert_eq!(j.says().unwrap().2, [ORDER]);
    fixed(&j);
    assert_eq!(j.read("BodyBlend_Body.buf"), blend(&[[20, 128], [131, 189], [188, 0]]));
}

/// Every number is there before and after, so nothing in the buffers tells an updated mod from an old one. Only the old hash does.
#[test]
fn a_dialyn_mod_made_after_the_update_is_left_alone() {
    let s = Index::get("zzz").unwrap().splits.iter().find(|s| s.character == "Dialyn").unwrap();
    let mut table = s.from[0].to[0].table("*").to_vec();
    assert!(table.iter().map(|b| b.0).eq(0..199) && table.iter().filter(|b| b.0 != b.1).count() == 33);
    table.sort_by_key(|b| b.1);
    assert!(table.iter().map(|b| b.1).eq(0..199));
    let every: Vec<[u32; 2]> = (0..201).map(|b| [b, 200 - b]).collect();
    let now = part("Body", [DIALYN[0], "3d7e53cf", DIALYN[2], DIALYN[3], DIALYN[4]], every.len(), "drawindexed = auto\n");
    // with the blend's hash, or with the position's alone, which never changed
    for ini in [now.clone(), now.replace("[TextureOverrideBodyBlend]\nhash = 3d7e53cf\n", "")] {
        let j = dialyn(ini, &every);
        let was = j.all();
        assert_eq!(j.says(), None);
        let db = Db::open(&j.root.join("gachamod.db")).unwrap();
        assert!(fix_dir(&db, "zzz", &j.m, &j.check(), Index::get("zzz").unwrap()).unwrap().is_none() && j.all() == was);
    }
}
