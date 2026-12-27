//! Takes back what a fix did by a pair of hashes that turned out wrong ("wrong" in the data, docs/fixers.md). `swap_doc` leaves the
//! old hash in a comment in the same section, so the old lines go back where they were, and whatever the player or the
//! author changed in the file since then stays. Switching in game moves a section's lines around (live.rs, `wrap_gated`), so the
//! comment can be anywhere in it. Owner: FIXES area.

use super::{hex8, own_line, Index, MARK};
use crate::keys::{header_name, kv, with_value, Doc};
use std::collections::HashSet;
use std::ops::Range;

/// One hash became the other by the data's pairs, with `wrong` also by the ones that turned out wrong.
fn leads(idx: &Index, from: &str, to: &str, wrong: bool) -> bool {
    let (mut seen, mut todo) = (HashSet::from([from]), vec![from]);
    while let Some(h) = todo.pop() {
        if h == to { return true; }
        let right = idx.steps.get(h).into_iter().flatten().map(|s| s.new.as_str());
        for n in right.chain(idx.wrong.get(h).filter(|_| wrong).into_iter().flatten().map(String::as_str)) {
            if seen.insert(n) { todo.push(n); }
        }
    }
    false
}

/// The only way from one hash to the other is over a pair that turned out wrong.
fn wrongly(idx: &Index, from: &str, to: &str) -> bool { !leads(idx, from, to, false) && leads(idx, from, to, true) }

/// What a comment of the fix says it replaced ("match_index_count = 300").
fn said(line: &str) -> Option<&str> { line.trim().strip_prefix("; ")?.strip_suffix(')')?.strip_suffix(MARK) }

/// The old hash in the comment a swap leaves: `; hash = <old> (before <version>, changed by gachamod)`. It stands in two halves
/// where another fixer would look for it (`fix_dir`).
pub(super) fn was(line: &str) -> Option<String> {
    let (old, _) = said(line)?.strip_prefix("hash = ")?.split_once(" (before ")?;
    hex8(&old.replace(' ', ""))
}

fn section_end(doc: &Doc, head: usize) -> usize { (head + 1..doc.lines.len()).find(|&n| header_name(&doc.lines[n]).is_some()).unwrap_or(doc.lines.len()) }

/// The first live line of one of these keys.
fn line_of(doc: &Doc, mut lines: Range<usize>, keys: &[&str]) -> Option<usize> { lines.find(|&n| kv(&doc.lines[n]).is_some_and(|(k, _)| keys.contains(&k.as_str()))) }

fn hash_in(doc: &Doc, lines: Range<usize>) -> Option<String> { line_of(doc, lines, &["hash"]).and_then(|n| hex8(kv(&doc.lines[n])?.1)) }

/// Undo every such swap in a file. Returns how many there were, and how many of them moved a texture.
pub(super) fn put_back(idx: &Index, doc: &mut Doc) -> (usize, usize) {
    let (mut n, mut textures, mut i) = (0, 0, 0);
    if idx.wrong.is_empty() || !doc.lines.iter().any(|l| l.contains(MARK)) { return (0, 0); }
    while i < doc.lines.len() {
        // what comes after a section that went moves up to its place
        if header_name(&doc.lines[i]).is_some() {
            if second_section(idx, doc, i) { (n, textures) = (n + 1, textures + 1); continue; }
            if swapped_hash(idx, doc, i) {
                n += 1;
                textures += usize::from(line_of(doc, i + 1..section_end(doc, i), &["this"]).is_some());
            }
        }
        i += 1;
    }
    (n, textures)
}

/// The second section a texture got goes as a whole. The one above it still has the old hash.
fn second_section(idx: &Index, doc: &mut Doc, head: usize) -> bool {
    let Some(comment) = (0..head).rev().find(|&n| !doc.lines[n].trim().is_empty()) else { return false };
    if !said(&doc.lines[comment]).is_some_and(|s| s.starts_with("the same texture for ")) { return false; }
    let end = section_end(doc, head);
    let above = (0..comment).rev().find(|&n| header_name(&doc.lines[n]).is_some()).unwrap_or(comment);
    let (Some(old), Some(new)) = (hash_in(doc, above..comment), hash_in(doc, head..end)) else { return false };
    if !wrongly(idx, &old, &new) { return false; }
    let last = (head..end).rev().find(|&n| own_line(&doc.lines[n])).unwrap_or(head);
    let first = if comment > 0 && doc.lines[comment - 1].trim().is_empty() { comment - 1 } else { comment };
    for _ in first..=last { doc.remove(first); }
    true
}

/// A swapped hash gets its old value again, and the index count beside it as well. After several updates a section has several
/// comments: the one to go back to is the last one before the wrong step, and what was right until then stays.
fn swapped_hash(idx: &Index, doc: &mut Doc, head: usize) -> bool {
    let end = section_end(doc, head);
    let Some(live) = line_of(doc, head + 1..end, &["hash"]) else { return false };
    let Some(new) = hash_in(doc, live..live + 1) else { return false };
    let olds: Vec<(usize, String)> = (head + 1..end).filter_map(|n| was(&doc.lines[n]).map(|h| (n, h))).collect();
    let wrong: Vec<&String> = olds.iter().map(|(_, h)| h).filter(|h| wrongly(idx, h, &new)).collect();
    let Some(back) = wrong.iter().find(|h| !wrong.iter().any(|o| o != *h && leads(idx, h, o, false))) else { return false };
    doc.lines[live] = with_value(&doc.lines[live], back);
    let mut gone: Vec<usize> = olds.iter().filter(|(_, o)| leads(idx, back, o, true)).map(|(n, _)| *n).collect();
    if let Some(count) = line_of(doc, head + 1..end, &["match_index_count", "match_vertex_count"]) {
        let comments: Vec<(usize, String)> = (head + 1..end).filter_map(|n| said(&doc.lines[n]).map(|s| (n, s.trim_end_matches(" (").to_string()))).collect();
        let added = comments.iter().find(|(_, s)| s.starts_with("how many indices ")).map(|(n, _)| *n);
        let changed: Vec<(usize, &str)> = comments.iter().filter_map(|(n, s)| kv(s).filter(|(k, _)| k.starts_with("match_")).map(|(_, v)| (*n, v))).collect();
        // one comment for each step that changed it
        let from = changed.len().saturating_sub(gone.len());
        if changed.len() < gone.len() && added.is_some() {
            gone.extend(added.into_iter().chain([count]).chain(changed.iter().map(|(n, _)| *n)));
        } else if let Some((_, v)) = changed.get(from) {
            doc.lines[count] = with_value(&doc.lines[count], v);
            gone.extend(changed[from..].iter().map(|(n, _)| *n));
        }
    }
    gone.sort_unstable();
    gone.dedup();
    for n in gone.into_iter().rev() { doc.remove(n); }
    true
}

#[cfg(test)]
mod tests {
    use super::super::{plan_of, swap_doc, Hop, Index, Newer, RawFile};
    use super::*;
    use std::collections::HashMap;

    /// The data of a game with the pair old > new taken back, and `more` as right pairs of later versions.
    fn index(wrong: &[(&str, &str)], more: &[(&str, &str)]) -> Index {
        let pair = |(old, new): &(&str, &str), w: bool| format!(r#"{{"old":"{old}","new":"{new}","character":"Ellen","part":"Body","kind":"blend"{}}}"#, if w { r#","unconfirmed":true,"wrong":true"# } else { "" });
        let block = |v: usize, hashes: Vec<String>| format!(r#"{{"version":"9.{v}","source":"a","hashes":[{}],"rules":[]}}"#, hashes.join(","));
        let mut blocks = vec![block(0, wrong.iter().map(|p| pair(p, true)).collect())];
        blocks.extend(more.iter().enumerate().map(|(i, p)| block(i + 1, vec![pair(p, false)])));
        let text = format!(r#"{{"current_version":"9.9","sources":[],"versions":[{}]}}"#, blocks.join(","));
        serde_json::from_str::<RawFile>(&text).unwrap();
        Index::build(&text, Newer::default())
    }

    fn hop(new: &str, kind: &str) -> Hop { Hop { new: new.into(), version: "9.0".into(), rank: 0, character: "Ellen".into(), part: "Body".into(), kind: kind.into(), reviewed: true, sure: true, ..Default::default() } }

    fn swapped(ini: &str, plan: &[(&str, Hop)], counts: &[(&str, u32)]) -> Doc {
        let mut doc = Doc::from_bytes(ini.as_bytes());
        let swaps: Vec<(String, Hop)> = plan.iter().map(|(o, h)| (o.to_string(), h.clone())).collect();
        swap_doc(&mut doc, &plan_of(&swaps), &counts.iter().map(|(h, n)| (h.to_string(), *n)).collect::<HashMap<_, _>>(), &mut HashSet::new());
        doc
    }

    fn text(doc: &Doc) -> String { String::from_utf8(doc.to_bytes()).unwrap() }

    const INI: &str = "[TextureOverrideBody]\r\nhash = 11111111\r\n  match_first_index = 0\r\nhandling = skip\r\n; mine\r\n\r\n[TextureOverrideFace]\r\nhash=22222222 \r\nthis = ResourceFace\r\n\r\n[ResourceFace]\r\nfilename = face.dds\r\n";

    #[test]
    fn a_swap_by_a_wrong_pair_goes_back_to_the_letter() {
        let plan = [("11111111", hop("aaaaaaaa", "blend")), ("22222222", hop("bbbbbbbb", "texture"))];
        let mut doc = swapped(INI, &plan, &[]);
        assert!(text(&doc).contains("[TextureOverrideFace_bbbbbbbb]") && text(&doc).contains("hash = aaaaaaaa"));
        // nothing is wrong with these pairs
        let was = doc.clone();
        assert_eq!(put_back(&index(&[("33333333", "aaaaaaaa")], &[("11111111", "aaaaaaaa"), ("22222222", "bbbbbbbb")]), &mut doc), (0, 0));
        assert_eq!(doc, was);
        // the player changed a line of the file since the fix
        let at = doc.lines.iter().position(|l| l == "filename = face.dds").unwrap();
        doc.lines[at] = "filename = other.dds".into();
        assert_eq!(put_back(&index(&[("11111111", "aaaaaaaa"), ("22222222", "bbbbbbbb")], &[]), &mut doc), (2, 1));
        assert_eq!(text(&doc), INI.replace("face.dds", "other.dds"));
    }

    #[test]
    fn only_the_wrong_one_of_several_goes_back() {
        let plan = [("11111111", hop("aaaaaaaa", "blend")), ("22222222", hop("bbbbbbbb", "texture"))];
        let mut doc = swapped(INI, &plan, &[]);
        assert_eq!(put_back(&index(&[("22222222", "bbbbbbbb")], &[("11111111", "aaaaaaaa")]), &mut doc), (1, 1));
        assert_eq!(text(&doc), text(&swapped(INI, &plan[..1], &[])));
    }

    /// Switching in game puts a gate around what a section does and moves its settings above it (live.rs). A fix keeps those
    /// fences whole, so taking the mod out of switching leaves the same file as if it had never been in.
    #[test]
    fn a_mod_that_is_switched_in_game_is_swapped_and_put_back_too() {
        const GATED: &str = "[TextureOverrideBody]\r\nhash = 11111111\r\n  match_first_index = 0\r\n; gachamod:begin\r\nif $\\gachamod\\live\\g6 == 8\r\nhandling = skip\r\nendif\r\n; gachamod:end\r\n; mine\r\n\r\n[TextureOverrideFace]\r\nhash=22222222 \r\n; gachamod:added\r\nmatch_priority = 0\r\n; gachamod:begin\r\nif $\\gachamod\\live\\g6 == 8\r\nthis = ResourceFace\r\nendif\r\n; gachamod:end\r\n\r\n[ResourceFace]\r\nfilename = face.dds\r\n";
        assert_eq!(crate::live::unwrap(GATED), INI);
        let plan = [("11111111", hop("aaaaaaaa", "blend")), ("22222222", hop("bbbbbbbb", "texture"))];
        let wrong = index(&[("11111111", "aaaaaaaa"), ("22222222", "bbbbbbbb")], &[]);
        let mut doc = swapped(GATED, &plan, &[]);
        assert_eq!(crate::live::unwrap(&text(&doc)), text(&swapped(INI, &plan, &[])));
        assert_eq!(put_back(&wrong, &mut doc), (2, 1));
        assert_eq!(text(&doc), GATED);
        // the fix came first: its comment went inside the gate with what the section does
        let mut doc = Doc::from_bytes(GATED.replace("hash = 11111111", "hash = aaaaaaaa").replace("handling = skip", "; hash = 11111111 (before 9.0, changed by gachamod)\r\nhandling = skip").as_bytes());
        assert_eq!(put_back(&wrong, &mut doc), (1, 0));
        assert_eq!(text(&doc), GATED);
    }

    /// The same for a section whose lines switching keeps in a list of their own (live/flow.rs).
    #[test]
    fn a_section_in_a_list_is_swapped_and_put_back_too() {
        let odd = INI.replace("handling = skip\r\n", "handling = skip\r\nelse\r\nib = null\r\n")
            .replace("this = ResourceFace\r\n", "this = ResourceFace\r\nelse if $a == 1\r\nthis = ResourceOther\r\nendif\r\n");
        let gated = crate::live::wrap(&odd, 6, 8).unwrap().unwrap();
        assert_eq!(gated.matches("\n[CommandListGachamod_").count(), 2, "{gated}");
        let plan = [("11111111", hop("aaaaaaaa", "blend")), ("22222222", hop("bbbbbbbb", "texture"))];
        let mut doc = swapped(&gated, &plan, &[("aaaaaaaa", 600)]);
        let want = text(&swapped(&odd, &plan, &[("aaaaaaaa", 600)]));
        assert!(want.contains("match_index_count = 600") && want.contains("[TextureOverrideFace_bbbbbbbb]"));
        assert_eq!(crate::live::unwrap(&text(&doc)), want);
        assert_eq!(put_back(&index(&[("11111111", "aaaaaaaa"), ("22222222", "bbbbbbbb")], &[]), &mut doc), (2, 1));
        assert_eq!(text(&doc), gated);
    }

    /// Two updates, one fix each. The step that was right keeps its comment, and a later right step falls with the wrong one before it.
    #[test]
    fn a_wrong_step_in_a_chain_goes_back_to_the_hash_before_it() {
        let one = swapped(INI, &[("11111111", hop("aaaaaaaa", "blend"))], &[]);
        let two = swapped(&text(&one), &[("aaaaaaaa", hop("cccccccc", "blend"))], &[]);
        assert_eq!(text(&two).matches(MARK).count(), 2);
        let mut doc = two.clone();
        assert_eq!(put_back(&index(&[("aaaaaaaa", "cccccccc")], &[("11111111", "aaaaaaaa")]), &mut doc), (1, 0));
        assert_eq!(doc, one);
        let mut doc = two;
        assert_eq!(put_back(&index(&[("11111111", "aaaaaaaa")], &[("aaaaaaaa", "cccccccc")]), &mut doc), (1, 0));
        assert_eq!(text(&doc), INI);
        // a fix that went over both steps at once left one comment
        let mut doc = swapped(INI, &[("11111111", hop("cccccccc", "blend"))], &[]);
        assert_eq!(put_back(&index(&[("11111111", "aaaaaaaa")], &[("aaaaaaaa", "cccccccc")]), &mut doc), (1, 0));
        assert_eq!(text(&doc), INI);
    }

    #[test]
    fn the_index_count_goes_back_with_the_hash() {
        let wrong = index(&[("11111111", "aaaaaaaa")], &[]);
        // one the fix put in
        let mut doc = swapped(INI, &[("11111111", hop("aaaaaaaa", "blend"))], &[("aaaaaaaa", 600)]);
        assert!(text(&doc).contains("match_index_count = 600"));
        assert_eq!(put_back(&wrong, &mut doc), (1, 0));
        assert_eq!(text(&doc), INI);
        // one the fix changed
        let ini = INI.replace("handling = skip", "\tmatch_index_count = 300\r\nhandling = skip");
        let mut doc = swapped(&ini, &[("11111111", hop("aaaaaaaa", "blend"))], &[("11111111", 300), ("aaaaaaaa", 600)]);
        assert!(text(&doc).contains("\tmatch_index_count = 600"));
        assert_eq!(put_back(&wrong, &mut doc), (1, 0));
        assert_eq!(text(&doc), ini);
    }
}
