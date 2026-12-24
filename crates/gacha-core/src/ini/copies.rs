//! Old copies of an ini left beside it: a fixer's backup ("BACKUP_1759892772.Astra.ini") or Explorer's "Astra - Copy.ini". The
//! loader only skips names that start with DISABLED, so it reads both, and the mod is drawn twice or its keys clash. A
//! file counts only when its name says copy, the ini it was made from is beside it and loads too, and it holds nothing of
//! its own: a second ini often carries a part or a toggle the first one lacks. Owner: FIXES area.

use super::{is_override, norm_hash, Ini, ModIni, Sec};
use std::collections::{HashMap, HashSet};

/// What people, Explorer and fixers put at the end of a copy's name.
const WORDS: [&str; 17] = ["copy", "copia", "cópia", "kopie", "copie", "kopia", "копия", "副本", "複製", "复制", "備份", "备份", "복사본", "コピー", "backup", "bak", "old"];
const GAP: [char; 4] = [' ', '_', '-', '.'];

/// A name (lowercase, without .ini) with one sign of a copy taken off: "backup_1759892772.astra", "astra - copy", "astra (2)" and
/// "old astra" give "astra". None when there is none.
fn made_from(name: &str) -> Option<&str> {
    // "RABBITFXBACKUP_x": the fixer's own name can come before the word
    if let Some(i) = name.find("backup").filter(|&i| name[..i].bytes().all(|b| b.is_ascii_alphabetic())) {
        let after = &name[i + 6..];
        let rest = after.trim_start_matches(GAP);
        if rest.len() < after.len() && !rest.is_empty() {
            // the time it was made
            let word = rest.trim_start_matches(|c: char| c.is_ascii_digit());
            let undated = word.trim_start_matches(GAP);
            let dated = rest.len() - word.len() >= 6 && undated.len() < word.len() && !undated.is_empty();
            return Some(if dated { undated } else { rest });
        }
    }
    if let Some(rest) = ["copy of ", "old ", "old_", "old-"].iter().find_map(|p| name.strip_prefix(p)).filter(|r| !r.is_empty()) { return Some(rest); }
    let numbered = name.strip_suffix(')').and_then(|n| n.rsplit_once('(')).filter(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    if let Some(rest) = numbered.map(|(r, _)| r.trim_end_matches(GAP)).filter(|r| !r.is_empty()) { return Some(rest); }
    let body = name.trim_end_matches(|c: char| c.is_ascii_digit());
    WORDS.iter().filter_map(|w| body.strip_suffix(w)).find_map(|r| { let s = r.trim_end_matches(GAP); (s.len() < r.len() && !s.is_empty()).then_some(s) })
}

fn hashes(ini: &Ini) -> HashSet<String> {
    ini.sections.iter().filter(|s| is_override(&s.lower)).flat_map(|s| s.get("hash").filter_map(norm_hash)).collect()
}

/// `copy` is `of` as it was before: every section of it is there too, four in five word for word, and nine in ten hashes. A
/// fixer that swapped a few hashes or added sections leaves such a backup. A short one has to be the same all through: the
/// second of two small inis often differs in nothing but its hash.
fn same_but_older(copy: &Ini, of: &Ini) -> bool {
    let line = |s: &Sec| s.lines.iter().map(|l| (l.lkey.clone(), l.value.as_deref().map(|v| v.to_lowercase().split_whitespace().collect::<String>()))).collect::<Vec<_>>();
    let mut there: HashMap<&str, &Sec> = HashMap::new();
    for s in &of.sections { there.entry(&s.lower).or_insert(s); }
    let named: Vec<&Sec> = copy.sections.iter().filter(|s| !s.lower.is_empty()).collect();
    if named.is_empty() || named.iter().any(|s| !there.contains_key(s.lower.as_str())) { return false; }
    let same = named.iter().filter(|s| line(s) == line(there[s.lower.as_str()])).count();
    if same < named.len() && (named.len() < 5 || same * 5 < named.len() * 4) { return false; }
    let (mine, theirs) = (hashes(copy), hashes(of));
    mine.difference(&theirs).count() * 10 <= mine.len()
}

/// The old copies among a mod's inis that load: (the copy, the ini it was made from), by index.
pub(super) fn old_copies(inis: &[ModIni]) -> Vec<(usize, usize)> {
    let place = |rel: &str| {
        let low = rel.to_lowercase();
        let (dir, file) = low.rsplit_once('/').map_or((String::new(), low.clone()), |(d, f)| (d.to_string(), f.to_string()));
        (dir, file.strip_suffix(".ini").unwrap_or(&file).to_string())
    };
    let places: Vec<(String, String)> = inis.iter().map(|m| place(&m.rel)).collect();
    let mut out = Vec::new();
    for (i, (dir, name)) in places.iter().enumerate() {
        let mut from = name.as_str();
        while let Some(f) = made_from(from) {
            from = f;
            // "x - Copy (2)" was made from "x - Copy" when that is there, else from "x"
            let Some(j) = places.iter().position(|(d, n)| d == dir && n == f) else { continue };
            if let (Ok(copy), Ok(of)) = (&inis[i].parsed, &inis[j].parsed) { if same_but_older(copy, of) { out.push((i, j)); } }
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copys_name_says_what_it_was_made_from() {
        let root = |n: &str| { let mut s = n; while let Some(r) = made_from(s) { s = r; } s.to_string() };
        for n in ["backup_1759892772.astra", "rabbitfxbackup_astra", "backup_astra", "astra - copy", "astra - copy (2)", "astra (1)", "astra_copy2", "astra.bak", "astra_old",
            "old astra", "copy of astra", "astra - 副本 - 副本", "astra - копия", "astra - copia", "astra_backup"] { assert_eq!(root(n), "astra", "{n}"); }
        // the word has to stand by itself, and there has to be a name left
        for n in ["gold", "cornucopia", "backup", "copy", "mod2", "backupcaesar", "photocopy", "(2)", "merged1"] { assert_eq!(root(n), n); }
        // a number that isn't a time is part of the name
        assert_eq!(root("backup_10trigger"), "10trigger");
        assert_eq!(root("backup_1755975706.0"), "0");
    }

    fn mods(files: &[(&str, &str)]) -> Vec<(String, String)> {
        let inis: Vec<ModIni> = files.iter().map(|(rel, text)| ModIni { rel: rel.to_string(), abs: rel.into(), parsed: Ok(super::super::parse(text)), text: text.to_string() }).collect();
        old_copies(&inis).into_iter().map(|(c, o)| (inis[c].rel.clone(), inis[o].rel.clone())).collect()
    }

    const NOW: &str = "[Constants]\nglobal persist $hat = 0\n[KeyHat]\nkey = VK_F6\ntype = cycle\n$hat = 0,1\n[TextureOverrideAstraHairIB]\nhash = 11223344\nmatch_priority = 0\n\
        [TextureOverrideAstraHairA]\nhash = 11223344\nmatch_first_index = 0\nib = ResourceHairA\n[TextureOverrideAstraBodyA]\nhash = 55667788\nib = ResourceBodyA\n[ResourceHairA]\nfilename = HairA.ib\n[ResourceBodyA]\nfilename = BodyA.ib\n";

    /// Thirty of these sat in one library: a fixer saves the ini under another name before every run, and the game reads both.
    #[test]
    fn a_backup_that_holds_nothing_of_its_own_is_an_old_copy() {
        // from before a fixer added a section
        let old = NOW.replace("[TextureOverrideAstraHairIB]\nhash = 11223344\nmatch_priority = 0\n", "");
        assert_eq!(mods(&[("Mod/Astra.ini", NOW), ("Mod/BACKUP_1759892772.Astra.ini", &old)]), [("Mod/BACKUP_1759892772.Astra.ini".to_string(), "Mod/Astra.ini".to_string())]);
        assert_eq!(mods(&[("Astra - Copy (2).ini", NOW), ("Astra - Copy.ini", NOW), ("ASTRA.ini", NOW)]).len(), 2);
        // two copies of a file that is gone: one of them is the mod now
        assert_eq!(mods(&[("Astra - Copy (2).ini", NOW), ("Astra - Copy.ini", NOW)]), [("Astra - Copy (2).ini".to_string(), "Astra - Copy.ini".to_string())]);
    }

    /// One click turns the copies off by name and nothing else, for a mod that is on and one that is off, and Undo names
    /// each file as it was.
    #[test]
    fn turning_the_copies_off_and_back() {
        use std::fs;
        let root = std::env::temp_dir().join(format!("gachamod-copies-{}", crate::library::new_id()));
        let mods = root.join("Mods");
        let sword = &NOW.replace("11223344", "1a2b3c4d").replace("55667788", "5a6b7c8d");
        for m in ["Astra", "DISABLED Ellen"] {
            let d = mods.join(m).join("Tachi");
            fs::create_dir_all(&d).unwrap();
            for f in ["HairA.ib", "BodyA.ib", "Tachi/HairA.ib", "Tachi/BodyA.ib"] { fs::write(mods.join(m).join(f), "x").unwrap(); }
            for (f, t) in [("Astra.ini", NOW), ("BACKUP_1759892772.Astra.ini", NOW), ("Tachi/Config.ini", sword), ("Tachi/RABBITFXBACKUP_Config.ini", sword), ("Tachi/BACKUP_1759892772.Alone.ini", "[KeyX]\nkey = 1\n")] {
                fs::write(mods.join(m).join(f), t).unwrap();
            }
        }
        let names = || { let mut v: Vec<String> = walkdir::WalkDir::new(&mods).into_iter().flatten().filter(|e| e.file_type().is_file() && e.path().extension().is_some_and(|x| x == "ini"))
            .map(|e| e.path().strip_prefix(&mods).unwrap().to_string_lossy().replace('\\', "/")).collect(); v.sort(); v };
        let before = names();
        let db = crate::db::Db::open(&root.join("gachamod.db")).unwrap();
        crate::games::save_paths(&db, "zzz", &crate::games::GamePaths { mods_dir: Some(mods.to_string_lossy().into_owned()), ..Default::default() }).unwrap();
        let shared = std::sync::Arc::new(std::sync::Mutex::new(db));
        let ids: Vec<(String, bool)> = crate::library::scan(&shared, "zzz").unwrap().iter().map(|m| (m.id.clone(), m.enabled)).collect();
        let db = shared.lock().unwrap();
        let found = || super::super::lint(&db, "zzz").unwrap().into_iter().map(|m| (m.mod_id, m.problems.into_iter().filter(|p| p.kind == "old_copy" || p.kind == "overlap").collect::<Vec<_>>())).filter(|(_, p)| !p.is_empty()).collect::<Vec<_>>();
        let ps = found();
        assert_eq!(ps.len(), 2);
        let mut undo = Vec::new();
        for (id, p) in ps {
            // said once, not also as files that draw over each other
            let [p] = p.as_slice() else { panic!("{p:?}") };
            assert_eq!((p.severity.as_str(), p.detail.as_str()), ("warn", "BACKUP_1759892772.Astra.ini and Tachi/RABBITFXBACKUP_Config.ini are old copies that the game loads too, so the mod gets drawn twice or the keys clash"));
            undo.push(super::super::apply_fix(&db, "zzz", &id, p.fix.as_ref().unwrap()).unwrap());
        }
        assert!(undo.iter().all(|b| b.label == "Turned off 2 old copies"));
        let off: Vec<String> = before.iter().map(|n| n.replace("/BACKUP_1759892772.Astra", "/DISABLED_BACKUP_1759892772.Astra").replace("/RABBITFX", "/DISABLED_RABBITFX")).collect();
        assert_eq!(names(), { let mut v = off; v.sort(); v });
        assert!(found().is_empty());
        for b in undo { crate::backups::restore(&db, &b.id).unwrap(); }
        assert_eq!(names(), before);
        drop(db);
        assert_eq!(crate::library::scan(&shared, "zzz").unwrap().iter().map(|m| (m.id.clone(), m.enabled)).collect::<Vec<_>>(), ids, "a mod that is off stays off");
        drop(shared);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_file_that_adds_something_is_never_an_old_copy() {
        let none: Vec<(String, String)> = Vec::new();
        // the mod's only ini, one in another folder, one whose name says nothing
        assert_eq!(mods(&[("BACKUP_1759892772.Astra.ini", NOW)]), none);
        assert_eq!(mods(&[("A/Astra.ini", NOW), ("B/Astra - Copy.ini", NOW)]), none);
        assert_eq!(mods(&[("Astra.ini", NOW), ("Astra2.ini", NOW)]), none);
        // a section the other lacks: a part of its own, or a newer version than the one beside it
        assert_eq!(mods(&[("Astra.ini", NOW), ("Astra - Copy.ini", &format!("{NOW}[KeyBow]\nkey = VK_F7\n"))]), none);
        // the same short text for another hash, as authors make them for a second texture
        let one = |h: &str| format!("[TextureOverrideMemories]\nhash = {h}\nthis = ResourceMemories\n[ResourceMemories]\nfilename = m.dds\n");
        assert_eq!(mods(&[("Memories.ini", &one("11223344")), ("Memories - 副本.ini", &one("55667788"))]), none);
        // many sections of the same names, half of them saying something else
        let other = NOW.replace("55667788", "99aabbcc").replace("BodyA.ib", "Other.ib").replace("HairA.ib", "Other2.ib").replace("0,1", "0,1,2");
        assert_eq!(mods(&[("Astra.ini", NOW), ("Astra - Copy.ini", &other)]), none);
        assert_eq!(mods(&[("Astra.ini", NOW), ("Astra - Copy.ini", "; empty\n")]), none);
    }
}
