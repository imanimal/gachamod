//! Textures at fixed slots. A mod can put its textures straight into the slots a mesh is drawn with (`ps-t14 = Resource...`),
//! and Endfield's updates moved those slots: the mod still shows, in yellow, green or black. The data says which update moved
//! them, by how much, and between which dates mods were made for the old places. Owner: FIXES area.

use super::MARK;
use crate::keys::{header_name, kv, Doc};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};

/// Slots from `from` on that sit `by` further along for a mod uploaded from `after` until `before` (unix seconds).
#[derive(Debug, Default, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub(super) struct SlotMove { pub version: String, pub after: i64, pub before: i64, pub from: u32, pub by: u32 }

/// The highest slot a game draws its own meshes with. Mods put their menus and extra shaders above it.
const LAST: u32 = 39;

/// `[TextureOverride]` sections and every command list they run, by lowercased name, over all of a mod's files.
fn drawn_with(docs: &[Doc]) -> HashSet<String> {
    let mut runs: HashMap<String, Vec<String>> = HashMap::new();
    for doc in docs {
        let mut sec = String::new();
        for line in &doc.lines {
            if let Some(h) = header_name(line) { sec = h.to_lowercase(); runs.entry(sec.clone()).or_default(); continue; }
            let Some((k, v)) = kv(line) else { continue };
            // a call into another file names its namespace: CommandList\MyMod\Draw is [CommandListDraw] there
            if k == "run" { runs.entry(sec.clone()).or_default().push(match v.to_lowercase().rsplit_once('\\') { Some((_, n)) => format!("commandlist{n}"), None => v.to_lowercase() }); }
        }
    }
    let mut todo: Vec<String> = runs.keys().filter(|s| s.starts_with("textureoverride")).cloned().collect();
    let mut seen: HashSet<String> = todo.iter().cloned().collect();
    while let Some(s) = todo.pop() {
        for r in runs.get(&s).into_iter().flatten().filter(|r| r.starts_with("commandlist")) {
            if seen.insert(r.clone()) { todo.push(r.clone()); }
        }
    }
    seen
}

/// A line with every `ps-tN` in it moved, or None when it names none of the moved slots.
fn moved(line: &str, mv: &SlotMove) -> Option<String> {
    let low = line.to_ascii_lowercase();
    let (mut out, mut from, mut hit) = (String::with_capacity(line.len() + 2), 0, false);
    while let Some(i) = low[from..].find("ps-t").map(|i| from + i + 4) {
        let digits = low[i..].bytes().take_while(u8::is_ascii_digit).count();
        out.push_str(&line[from..i]);
        from = i + digits;
        match low[i..from].parse::<u32>() {
            Ok(n) if (mv.from..=LAST).contains(&n) => { out.push_str(&(n + mv.by).to_string()); hit = true; }
            _ => out.push_str(&line[i..from]),
        }
    }
    out.push_str(&line[from..]);
    hit.then_some(out)
}

/// The lines to move in one file: (line, what it becomes). A list of slots to look textures up in (`CheckTextureOverride`)
/// covers a whole range, so it stays.
fn edits(doc: &Doc, drawn: &HashSet<String>, mv: &SlotMove) -> Vec<(usize, String)> {
    let mut on = false;
    doc.lines.iter().enumerate().filter_map(|(i, line)| {
        if let Some(h) = header_name(line) { on = drawn.contains(&h.to_lowercase()); return None; }
        let t = line.trim();
        if !on || t.is_empty() || t.starts_with(';') || t.to_ascii_lowercase().starts_with("checktextureoverride") { return None; }
        Some((i, moved(line, mv)?))
    }).collect()
}

/// A file of one of the shared libraries a mod may carry (RabbitFX finds the slots itself).
fn library(doc: &Doc) -> bool {
    doc.lines.iter().map_while(|l| header_name(l).is_none().then(|| kv(l))).flatten().any(|(k, v)| k == "namespace" && v.to_lowercase().contains("rabbitfx"))
}

fn note(mv: &SlotMove) -> String { format!("; the textures from slot {} on moved by {} for {} ({MARK})", mv.from, mv.by, mv.version) }

/// Whether a mod puts textures of its own into slots `mv` moved, and nobody moved them yet.
pub(super) fn needs(docs: &[Doc], mv: &SlotMove) -> bool {
    if docs.iter().any(|d| d.lines.iter().any(|l| l.trim() == note(mv))) { return false; }
    let drawn = drawn_with(docs);
    docs.iter().filter(|d| !library(d)).any(|d| edits(d, &drawn, mv).iter().any(|(i, _)| {
        kv(&d.lines[*i]).is_some_and(|(k, v)| k.starts_with("ps-t") && v.to_lowercase().contains("resource"))
    }))
}

/// Move the slots in a mod's files. The first line of each changed file says so, so it isn't done twice.
pub(super) fn shift(docs: &mut [Doc], mv: &SlotMove) -> usize {
    let drawn = drawn_with(docs);
    let mut n = 0;
    for doc in docs.iter_mut().filter(|d| !library(d)) {
        let todo = edits(doc, &drawn, mv);
        if todo.is_empty() { continue; }
        n += todo.len();
        for (i, line) in todo { doc.lines[i] = line; }
        doc.insert(0, note(mv));
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(s: &str) -> Doc { Doc::from_bytes(s.as_bytes()) }
    fn text(d: &Doc) -> String { String::from_utf8(d.to_bytes()).unwrap() }
    const MV: SlotMove = SlotMove { version: String::new(), after: 0, before: 0, from: 11, by: 1 };

    #[test]
    fn only_what_the_mesh_is_drawn_with_moves() {
        let mut d = [doc("[TextureOverride_Component0]\r\nhash = 11223344\r\nrun = CommandList_Textures\r\nCheckTextureOverride = ps-t14\r\n\
            [CommandList_Textures]\r\nResourceBak = ref PS-T14\r\n  ps-t14 = ref Resource_Body\r\nps-t1 = Resource_Normal\r\nif ps-t24 == null && $x == 14\r\nps-t120 = Resource_Mask\r\n;ps-t14 = Resource_Old\r\nendif\r\n\
            [CommandListMenu]\r\nps-t14 = ResourceIcon\r\n[CustomShaderMenu]\r\nps-t11 = ResourceIcon\r\n[Present]\r\nrun = CommandListMenu\r\n")];
        assert!(needs(&d, &MV));
        assert_eq!(shift(&mut d, &MV), 3);
        assert_eq!(text(&d[0]), "; the textures from slot 11 on moved by 1 for  (changed by gachamod)\r\n[TextureOverride_Component0]\r\nhash = 11223344\r\nrun = CommandList_Textures\r\nCheckTextureOverride = ps-t14\r\n\
            [CommandList_Textures]\r\nResourceBak = ref PS-T15\r\n  ps-t15 = ref Resource_Body\r\nps-t1 = Resource_Normal\r\nif ps-t25 == null && $x == 14\r\nps-t120 = Resource_Mask\r\n;ps-t14 = Resource_Old\r\nendif\r\n\
            [CommandListMenu]\r\nps-t14 = ResourceIcon\r\n[CustomShaderMenu]\r\nps-t11 = ResourceIcon\r\n[Present]\r\nrun = CommandListMenu\r\n");
        // once is enough
        assert!(!needs(&d, &MV));
    }

    #[test]
    fn a_list_in_another_file_counts_and_a_library_or_a_mod_without_slots_does_not() {
        let mut d = [
            doc("[TextureOverride_Component0]\nhash = 11223344\nrun = CommandList\\Me\\Draw\n"),
            doc("namespace = Me\n[CommandListDraw]\nps-t14 = Resource_Body\n"),
            doc("namespace = RabbitFX\n[CommandListSetTextures]\nps-t14 = ResourceDiffuse\n[TextureOverrideAny]\nps-t15 = ResourceDiffuse\n"),
        ];
        assert_eq!(shift(&mut d, &MV), 1);
        assert!(text(&d[1]).contains("ps-t15 = Resource_Body") && text(&d[2]).contains("ps-t14 = ResourceDiffuse"));
        // textures found by their hash, or put in through RabbitFX, don't care about slots
        let by_hash = [doc("[TextureOverride_Component0]\nhash = 11223344\nResource\\RabbitFX\\Diffuse = ref Resource_Body\nrun = CommandList\\RabbitFX\\SetTextures\nps-t14 = null\n[TextureOverride_Texture0]\nhash = 55667788\nthis = Resource_Body\n")];
        assert!(!needs(&by_hash, &MV));
    }
}
