//! The table of "Fix All Character Mods" in gi.json (source "silentnightsound-gi-fix", docs/fixers.md "Genshin Impact"): it loads,
//! its chains end where it says the game is now, mods of every age come through it, its author is named, and it can be taken out
//! again. The inis are laid out as GIMI's exporter writes them, with the hashes of real mods. Owner: FIXES area.

use super::*;
use crate::db::Shared;

const ID: &str = "silentnightsound-gi-fix";
const TEXT: &str = include_str!("../../data/fixes/gi.json");

fn raw() -> RawFile { serde_json::from_str(TEXT).unwrap() }

/// Genshin's data with everything of this source taken out, as `scripts/gi-fix-table.py out=1` does it.
fn without() -> String {
    let mut j: Value = serde_json::from_str(TEXT).unwrap();
    for (list, key) in [("sources", "id"), ("versions", "source"), ("conflicts", "source")] { j[list].as_array_mut().unwrap().retain(|x| x[key] != ID); }
    j.to_string()
}

/// Every character of Genshin the app knows.
fn everybody() -> Matcher {
    let j: Value = serde_json::from_str(include_str!("../../data/characters/gi.json")).unwrap();
    Matcher::new("gi", &j["characters"].as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap().to_string()).collect::<Vec<_>>())
}

#[test]
fn every_chain_of_the_table_ends_at_a_hash_it_calls_current() {
    let (raw, gi, mt) = (raw(), Index::get("gi").unwrap(), everybody());
    let mut who = Who::new(&mt);
    let pairs: Vec<&RawPair> = raw.versions.iter().filter(|b| b.source == ID).flat_map(|b| &b.hashes).filter(|p| !p.unconfirmed).collect();
    assert!(pairs.len() > 400, "{}", pairs.len());
    let (olds, news): (HashSet<&str>, HashSet<&str>) = (pairs.iter().map(|p| p.old.as_str()).collect(), pairs.iter().map(|p| p.new.as_str()).collect());
    for p in &pairs {
        // a weapon's or an object's pair holds for every mod
        let character = if p.character.is_empty() { "Xiao".to_string() } else { who.of(&p.character).unwrap_or_else(|| panic!("nobody is called {}", p.character)) };
        let hop = resolve(gi, &p.old, Some(&character), &mut who).unwrap_or_else(|| panic!("{} {} {} goes nowhere", p.character, p.part, p.old));
        assert!(news.contains(hop.new.as_str()) && !olds.contains(hop.new.as_str()), "{} {} {} ends at {}", p.character, p.part, p.old, hop.new);
        assert!(resolve(gi, &hop.new, Some(&character), &mut who).is_none(), "{} is outdated too", hop.new);
        assert_eq!(gi.named(&hop.credits).iter().map(|c| c.by.as_str()).collect::<Vec<_>>(), ["SilentNightSound, Gustav0_"], "{}", p.old);
    }
    // no way leads back to where it began
    for p in &pairs {
        let (mut todo, mut seen) = (vec![p.new.as_str()], HashSet::new());
        while let Some(h) = todo.pop() {
            assert_ne!(h, p.old, "{} comes back", p.old);
            if seen.insert(h) { todo.extend(pairs.iter().filter(|q| q.old == h).map(|q| q.new.as_str())); }
        }
    }
}

/// Two pairs that call one hash different things: one of them is wrong. Our own data had Jean's vertex limit become her index buffer.
#[test]
fn a_hash_is_one_kind_of_buffer() {
    let mut kinds: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for p in raw().versions.into_iter().flat_map(|b| b.hashes).filter(|p| !p.unconfirmed && p.kind != "other") {
        for h in [p.old, p.new] { kinds.entry(h).or_default().insert(p.kind.clone()); }
    }
    kinds.retain(|_, k| k.len() > 1);
    assert!(kinds.is_empty(), "{kinds:?}");
}

/// A part as GIMI's exporter writes it: position, blend, texcoord, vertex limit, index buffer and a piece of it.
fn gimi(name: &str, [position, blend, texcoord, draw, ib]: [&str; 5]) -> String {
    format!("; {name}\r\n\r\n[TextureOverride{name}Position]\r\nhash = {position}\r\nvb0 = Resource{name}Position\r\n\r\n\
        [TextureOverride{name}Blend]\r\nhash = {blend}\r\nvb1 = Resource{name}Blend\r\nhandling = skip\r\ndraw = 4,0 \r\n\r\n\
        [TextureOverride{name}Texcoord]\r\nhash = {texcoord}\r\nvb1 = Resource{name}Texcoord\r\n\r\n[TextureOverride{name}VertexLimitRaise]\r\nhash = {draw}\r\n\r\n\
        [TextureOverride{name}IB]\r\nhash = {ib}\r\nhandling = skip\r\ndrawindexed = auto\r\n\r\n\
        [TextureOverride{name}Head]\r\nhash = {ib}\r\nmatch_first_index = 0\r\nib = Resource{name}HeadIB\r\nps-t0 = Resource{name}HeadDiffuse\r\n\r\n\
        [Resource{name}Position]\r\ntype = Buffer\r\nstride = 40\r\nfilename = {name}Position.buf\r\n\r\n[Resource{name}Blend]\r\ntype = Buffer\r\nstride = 32\r\nfilename = {name}Blend.buf\r\n\r\n\
        [Resource{name}Texcoord]\r\ntype = Buffer\r\nstride = 12\r\nfilename = {name}Texcoord.buf\r\n\r\n[Resource{name}HeadIB]\r\ntype = Buffer\r\nformat = DXGI_FORMAT_R32_UINT\r\nfilename = {name}Head.ib\r\n\r\n\
        [Resource{name}HeadDiffuse]\r\nfilename = {name}HeadDiffuse.dds\r\n")
}

/// Four vertices on these bones, a slot without weight among them.
fn blend(bones: &[[u32; 2]; 4]) -> Vec<u8> {
    bones.iter().flat_map(|b| [0.75f32.to_bits(), 0.25f32.to_bits(), 0, 0, b[0], b[1], 0, 0]).flat_map(u32::to_le_bytes).collect()
}

/// A library of Genshin mods in a folder of its own, found by the app's own scan.
struct Library { root: PathBuf, db: Shared }
impl Library {
    fn new() -> Library {
        let root = std::env::temp_dir().join(format!("gachamod-gi-table-{}", crate::library::new_id()));
        std::fs::create_dir_all(root.join("Mods")).unwrap();
        let db = Db::open(&root.join("gachamod.db")).unwrap();
        crate::games::save_paths(&db, "gi", &crate::games::GamePaths { mods_dir: Some(root.join("Mods").to_string_lossy().into_owned()), ..Default::default() }).unwrap();
        Library { root, db: std::sync::Arc::new(std::sync::Mutex::new(db)) }
    }
    fn put(&self, character: &str, name: &str, files: &[(&str, &[u8])]) -> ModEntry {
        let dir = self.root.join("Mods").join(character).join(name);
        std::fs::create_dir_all(&dir).unwrap();
        for (file, bytes) in files { std::fs::write(dir.join(file), bytes).unwrap(); }
        crate::library::scan(&self.db, "gi").unwrap().into_iter().find(|m| m.name == name).unwrap()
    }
    fn says(&self, m: &ModEntry) -> Option<ModHealth> { health(&self.db, "gi").unwrap().into_iter().find(|h| h.mod_id == m.id) }
    fn files(&self, m: &ModEntry) -> BTreeMap<String, Vec<u8>> {
        std::fs::read_dir(&m.path).unwrap().map(|e| e.unwrap()).map(|e| (e.file_name().to_string_lossy().into_owned(), std::fs::read(e.path()).unwrap())).collect()
    }
    fn ini(&self, m: &ModEntry) -> String { String::from_utf8(self.files(m)["mod.ini"].clone()).unwrap() }
}
impl Drop for Library { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.root); } }

fn by(h: &ModHealth) -> Vec<&str> { h.credits.iter().map(|c| c.support.as_str()).collect() }
const KOFI: [&str; 1] = ["https://ko-fi.com/silentnightsound"];

/// One mod from each time, through the app's own scan, check, fix and Undo.
#[test]
fn mods_from_4_5_and_7_get_todays_hashes_and_todays_stay_as_they_are() {
    let l = Library::new();
    for (character, since, old, now) in [
        // 4.0, two updates on: 4.1 changed the vertex limit, 4.3 the index buffer
        ("Hu Tao", "4.1", ["dd16576c", "c0d8ae1a", "2f2b1a6b", "60345291", "0535853d"], ["dd16576c", "c0d8ae1a", "2f2b1a6b", "e9d17db6", "3de1efe2"]),
        // 4.4, when Xianyun came
        ("Xianyun", "4.5", ["469f6119", "0a0a0a01", "55233416", "0a0a0a02", "b8cfed01"], ["39838e8f", "0a0a0a01", "3e5e310f", "0a0a0a02", "7f79ea6e"]),
        // 5.3, Mavuika's helmet, which our own data had only a piece of; new mods went by the old ones until 6.2. The vertex limit stays,
        // though the table says otherwise
        ("Mavuika", "6.2", ["834cea18", "8b254dde", "02c6dd96", "ddeec9b7", "5bee95b2"], ["b467ca3e", "2126e820", "35df319d", "ddeec9b7", "59eb991a"]),
        // 7.0 and 7.1
        ("Odette", "7.2", ["1ef5195e", "0ea973a0", "b7399f02", "c82fb483", "bf1830b6"], ["6e92bf69", "c4d1b435", "ed9888ab", "919d78ee", "f5bcaac2"]),
    ] {
        let m = l.put(character, &format!("{character} mod"), &[("mod.ini", gimi("Old", old).as_bytes())]);
        let was = l.files(&m);
        let h = l.says(&m).unwrap_or_else(|| panic!("{character}'s mod is outdated"));
        assert_eq!((h.status.as_str(), h.since.as_deref(), h.reviewed, h.auto), ("broken", Some(since), true, true), "{character}: {:?}", h.reasons);
        assert_eq!(by(&h), KOFI, "{character}: named before the fix");
        let done = fix(&l.db, "gi", std::slice::from_ref(&m.id)).unwrap();
        assert_eq!(done.changed.len(), 1, "{character}: {:?}", done.skipped);
        let live: Vec<String> = l.ini(&m).lines().filter_map(|x| x.strip_prefix("hash = ").map(|h| h.trim().to_string())).collect();
        assert_eq!(live, [now[0], now[1], now[2], now[3], now[4], now[4]], "{character}");
        let h = l.says(&m).unwrap();
        assert_eq!((h.status.as_str(), by(&h).as_slice()), ("fixed", KOFI.as_slice()), "{character}: named after it too");
        backups::restore(&l.db.lock().unwrap(), &done.changed[0].backup.id).unwrap();
        assert_eq!(l.files(&m), was, "{character}: Undo");
    }
    // Columbina from 6.3, whose hashes no update changed, and Odette as authors make her since 7.2
    for (character, hashes) in [("Columbina", ["641ebf44", "aeb1fc26", "99b9c6f0", "0a0a0a03", "046eaa73"]), ("Odette", ["6e92bf69", "c4d1b435", "ed9888ab", "919d78ee", "f5bcaac2"])] {
        let m = l.put(character, &format!("{character} today"), &[("mod.ini", gimi("New", hashes).as_bytes())]);
        let was = l.files(&m);
        assert!(l.says(&m).is_none(), "{character}");
        assert!(fix(&l.db, "gi", std::slice::from_ref(&m.id)).unwrap().changed.is_empty());
        assert_eq!(l.files(&m), was);
    }
}

/// The table showed that one of our own pairs was wrong. A mod gets its vertex limit back when an older gachamod changed it by that.
#[test]
fn jeans_vertex_limit_is_hers_again() {
    let l = Library::new();
    let jean = |draw: &str| gimi("Jean", ["0a0a0a01", "0a0a0a02", "0a0a0a03", draw, "115737ff"]);
    assert!(l.says(&l.put("Jean", "Today", &[("mod.ini", jean("6fe07e12").as_bytes())])).is_none());
    for (name, was) in [("From 4.1", "6fe07e12"), ("From 4.0", "e6055135")] {
        let ini = jean("115737ff").replacen("hash = 115737ff", &format!("; hash = {was} (before 4.3, changed by gachamod)\r\nhash = 115737ff"), 1);
        let m = l.put("Jean", name, &[("mod.ini", ini.as_bytes())]);
        assert_eq!(l.says(&m).map(|h| (h.status, h.wrong)), Some(("broken".into(), 1)), "{name}");
        assert_eq!(fix(&l.db, "gi", std::slice::from_ref(&m.id)).unwrap().changed.len(), 1);
        let ini = l.ini(&m);
        assert!(ini.contains("\r\nhash = 6fe07e12\r\n") && ini.matches("\r\nhash = 115737ff\r\n").count() == 2, "{name}: {ini}");
        assert!(l.says(&m).is_none_or(|h| h.status == "fixed"), "{name}");
    }
}

const AMBER: [&str; 5] = ["caddc4c6", "ca5bd26e", "e3047676", "870a7499", "9976d124"];

/// 4.4 gave Amber's model other bone numbers. With new hashes alone her mods hang on the wrong bones while they read as fixed.
#[test]
fn a_mod_with_other_bones_gets_their_numbers_too() {
    let l = Library::new();
    let (old, now) = (blend(&[[0, 1], [2, 13], [77, 40], [5, 5]]), blend(&[[7, 6], [9, 77], [5, 61], [29, 29]]));
    let m = l.put("Amber", "Bunny", &[("mod.ini", gimi("Amber", AMBER).as_bytes()), ("AmberBlend.buf", &old)]);
    let was = l.files(&m);
    let h = l.says(&m).unwrap();
    // nobody has seen one of these in the game yet, so it's offered as a possible fix and never goes in by itself
    assert_eq!((h.status.as_str(), h.since.as_deref(), h.reviewed, h.auto, h.needs_author), ("broken", Some("4.1"), false, false, false));
    assert_eq!(h.reasons[0], "Made for Amber before game version 4.4. The model's bones have other numbers since then");
    assert_eq!(by(&h), KOFI);
    let done = fix(&l.db, "gi", std::slice::from_ref(&m.id)).unwrap();
    assert_eq!(done.changed.len(), 1, "{:?}", done.skipped);
    let ini = l.ini(&m);
    for part in [
        "hash = ca5b d26e (before 4.4 with its bones, changed by gachamod)\r\nhash = 36d20a67\r\nvb1 = ResourceAmberBlend\r\n", "\r\nhash = a2ea4b2d\r\n", "\r\nhash = 81b777ca\r\n", "\r\nhash = 0eef5bbe\r\n", "\r\nhash = b03c7e30\r\n",
        "; filename = AmberBlend.buf (changed by gachamod)\r\nfilename = AmberBlend_Bones44.buf\r\n",
    ] { assert!(ini.contains(part), "no {part:?} in\n{ini}"); }
    let files = l.files(&m);
    assert!(files["AmberBlend_Bones44.buf"] == now && files["AmberBlend.buf"] == old, "the author's file stays");
    // the fixer looks for its hashes anywhere in the text, and one it finds makes it give the bones new numbers once more
    for h in raw().versions.iter().filter(|b| b.source == ID).flat_map(|b| &b.hashes) { assert!(h.unconfirmed || !ini.contains(&h.old), "{} is still in the text", h.old); }
    let h = l.says(&m).unwrap();
    assert_eq!((h.status.as_str(), by(&h).as_slice()), ("fixed", KOFI.as_slice()));
    assert!(fix(&l.db, "gi", std::slice::from_ref(&m.id)).unwrap().changed.is_empty(), "once is enough");
    backups::restore(&l.db.lock().unwrap(), &done.changed[0].backup.id).unwrap();
    assert_eq!(l.files(&m), was);

    // what a fix before this data did: the hashes only
    let mut half = gimi("Amber", ["a2ea4b2d", "36d20a67", "81b777ca", "0eef5bbe", "b03c7e30"]).replace("hash = 36d20a67", "; hash = ca5bd26e (before 4.4, changed by gachamod)\r\nhash = 36d20a67");
    half = half.replace("hash = a2ea4b2d", "; hash = caddc4c6 (before 4.4, changed by gachamod)\r\nhash = a2ea4b2d");
    let m = l.put("Amber", "Half", &[("mod.ini", half.as_bytes()), ("AmberBlend.buf", &old)]);
    let h = l.says(&m).unwrap();
    assert!(h.status == "broken" && h.reasons.iter().any(|r| r.starts_with("An earlier gachamod fix changed only the hashes")), "{:?}", h.reasons);
    fix(&l.db, "gi", std::slice::from_ref(&m.id)).unwrap();
    assert_eq!(l.files(&m)["AmberBlend_Bones44.buf"], now);
    assert!(l.says(&m).is_none_or(|h| h.status == "fixed"));

    // made for the model as it is now, or given a section for it by the author
    let m = l.put("Amber", "New", &[("mod.ini", gimi("Amber", ["a2ea4b2d", "36d20a67", "81b777ca", "0eef5bbe", "b03c7e30"]).as_bytes()), ("AmberBlend.buf", &now)]);
    assert!(l.says(&m).is_none());
    let both = format!("{}[TextureOverrideAmberBlend44]\r\nhash = 36d20a67\r\nvb1 = ResourceAmberBlend44\r\n", gimi("Amber", ["a2ea4b2d", "ca5bd26e", "81b777ca", "0eef5bbe", "b03c7e30"]));
    let m = l.put("Amber", "Both", &[("mod.ini", both.as_bytes()), ("AmberBlend.buf", &old)]);
    assert!(l.says(&m).is_none(), "{:?}", l.says(&m));
}

/// Each of the seven, by the numbers of the table, and never twice: the fixer looks for these hashes anywhere in the text, and
/// Barbara's has no letter that could tell it apart.
#[test]
fn all_seven_models_are_brought_over_once() {
    let l = Library::new();
    let raw = raw();
    let rules: Vec<&Value> = raw.versions.iter().filter(|b| b.source == ID).flat_map(|b| &b.rules).filter(|r| r["kind"] == "bones").collect();
    assert_eq!(rules.len(), 7);
    for r in rules {
        let (who, from) = (r["character"].as_str().unwrap(), &r["split"]["from"][0]);
        let old = from["old"].as_object().unwrap().keys().next().unwrap().clone();
        let new = r["split"]["parts"][0]["hashes"]["blend"].as_str().unwrap();
        let table: Vec<[u32; 2]> = serde_json::from_value(from["to"][0]["bones"]["*"].clone()).unwrap();
        let last = table.len() - 1;
        let bones = |n: usize| [[table[0][n], table[1][n]], [table[2][n], table[3][n]], [table[last][n], table[last - 1][n]], [table[last / 2][n], table[7][n]]];
        let m = l.put(who, &format!("{who} old"), &[("mod.ini", gimi("X", ["0a0a0a05", &old, "0a0a0a06", "0a0a0a07", "0a0a0a08"]).as_bytes()), ("XBlend.buf", &blend(&bones(0)))]);
        assert_eq!(l.says(&m).map(|h| (h.status, h.auto)), Some(("broken".into(), false)), "{who}");
        assert_eq!(fix(&l.db, "gi", std::slice::from_ref(&m.id)).unwrap().changed.len(), 1, "{who}");
        let (files, ini) = (l.files(&m), l.ini(&m));
        let made = files.iter().find(|(n, _)| n.starts_with("XBlend_Bones")).unwrap_or_else(|| panic!("{who}: {:?}", files.keys()));
        assert!(*made.1 == blend(&bones(1)) && ini.contains(made.0.as_str()) && ini.contains(&format!("\r\nhash = {new}\r\n")) && !ini.contains(&old), "{who}: {ini}");
        assert_eq!(l.says(&m).map(|h| h.status), Some("fixed".into()), "{who}");
    }
}

/// A merged mod binds a blend for each of its skins, in a command list.
#[test]
fn every_blend_of_a_merged_mod_gets_the_numbers() {
    let l = Library::new();
    let ini = "[TextureOverrideXiaoBlend]\nhash = 65a5e725\nrun = CommandListXiaoBlend\n\n[CommandListXiaoBlend]\nif $swapvar == 0\n\tvb1 = ResourceXiaoBlend.0\n\thandling = skip\n\tdraw = 4,0\nelse if $swapvar == 1\n\tvb1 = ResourceXiaoBlend.1\n\thandling = skip\n\tdraw = 4,0\nendif\n\n\
        [ResourceXiaoBlend.0]\ntype = Buffer\nstride = 32\nfilename = .\\a\\XiaoBlend.buf\n[ResourceXiaoBlend.1]\ntype = Buffer\nstride = 32\nfilename = \"b/XiaoBlend.buf\"\n";
    let m = l.put("Xiao", "Merged", &[("mod.ini", ini.as_bytes())]);
    for (dir, bones) in [("a", [[0, 1], [1, 2], [2, 3], [3, 4]]), ("b", [[95, 94], [94, 93], [93, 92], [92, 91]])] {
        std::fs::create_dir_all(Path::new(&m.path).join(dir)).unwrap();
        std::fs::write(Path::new(&m.path).join(dir).join("XiaoBlend.buf"), blend(&bones)).unwrap();
    }
    assert_eq!(fix(&l.db, "gi", std::slice::from_ref(&m.id)).unwrap().changed.len(), 1);
    let ini = std::fs::read_to_string(Path::new(&m.path).join("mod.ini")).unwrap();
    assert!(ini.contains("\nfilename = .\\a\\XiaoBlend_Bones44.buf\n") && ini.contains("\nfilename = \"b/XiaoBlend_Bones44.buf\"\n"), "{ini}");
    let read = |dir: &str| std::fs::read(Path::new(&m.path).join(dir).join("XiaoBlend_Bones44.buf")).unwrap();
    assert_eq!((read("a"), read("b")), (blend(&[[8, 47], [47, 37], [37, 7], [7, 12]]), blend(&[[46, 2], [2, 3], [3, 4], [4, 1]])));
}

/// What gachamod can't follow goes to the fixer the numbers come from, with nothing changed.
#[test]
fn a_blend_that_cannot_be_read_is_left_for_the_fixer() {
    let l = Library::new();
    let ini = gimi("Amber", AMBER);
    for (name, ini, bytes) in [
        ("No file", ini.clone(), None),
        // a bone the model never had
        ("Odd bone", ini.clone(), Some(blend(&[[0, 1], [78, 1], [1, 1], [1, 1]]))),
        ("Half a vertex", ini.clone(), Some(vec![0; 40])),
        ("Used twice", format!("{ini}[TextureOverrideAmberCNBlend]\r\nhash = 0a0a0a04\r\nvb1 = ResourceAmberBlend\r\n"), Some(blend(&[[0, 1]; 4]))),
    ] {
        let mut files: Vec<(&str, &[u8])> = vec![("mod.ini", ini.as_bytes())];
        if let Some(b) = &bytes { files.push(("AmberBlend.buf", b)); }
        let m = l.put("Amber", name, &files);
        let h = l.says(&m).unwrap();
        assert_eq!((h.status.as_str(), h.needs_author, h.reasons[0].as_str()), ("unfixable", false, "A free program, Fix All Character Mods, may repair it for Amber's 4.4 change"), "{name}");
        assert_eq!(h.tool.as_ref().map(|t| (t.url.as_str(), t.by.as_str(), t.support.as_str())), Some(("https://gamebanana.com/tools/16433", "SilentNightSound, Gustav0_", KOFI[0])), "{name}");
        let was = l.files(&m);
        assert!(fix(&l.db, "gi", std::slice::from_ref(&m.id)).unwrap().changed.is_empty());
        assert_eq!(l.files(&m), was, "{name}");
    }
}

/// Its author can ask for it back at any time. One filter takes it out, and the rest goes on: nothing is said in their name, and the
/// seven models whose bones only this table knows are left alone.
#[test]
fn the_data_works_without_the_table() {
    let text = without();
    let raw: RawFile = serde_json::from_str(&text).unwrap();
    let (idx, all, mt) = (Index::build(&text, Newer::default()), Index::get("gi").unwrap(), everybody());
    assert!(idx.pairs > 400 && idx.pairs < all.pairs && idx.splits.is_empty() && !idx.sources.iter().any(|s| s.id == ID || s.credit));
    let mut who = Who::new(&mt);
    // every pair of our own leads where it does with the table, or on the way there
    for p in raw.versions.iter().flat_map(|b| &b.hashes).filter(|p| !p.unconfirmed && !p.character.is_empty()) {
        let character = who.of(&p.character).unwrap();
        let hop = resolve(&idx, &p.old, Some(&character), &mut who).unwrap_or_else(|| panic!("{} goes nowhere", p.old));
        assert!(hop.credits.is_empty());
        let end = resolve(all, &p.old, Some(&character), &mut who).unwrap().new;
        assert!(hop.new == end || resolve(all, &hop.new, Some(&character), &mut who).is_some_and(|h| h.new == end), "{} goes to {}, with the table to {end}", p.old, hop.new);
    }
    let dir = std::env::temp_dir().join(format!("gachamod-fixes-{}", crate::library::new_id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("mod.ini"), gimi("Amber", AMBER)).unwrap();
    std::fs::write(dir.join("AmberBlend.buf"), blend(&[[0, 1]; 4])).unwrap();
    let c = check_dir(&idx, &dir, Some("Amber"), &mut who);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(c.needs_author && c.credits.is_empty());
    assert_eq!(c.needs[0].0, "Amber's model hangs on other bones since 4.4, so the mod looks bent in game, and gachamod doesn't know the new bones yet");
}
