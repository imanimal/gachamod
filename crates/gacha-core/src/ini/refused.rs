//! What the loader refuses or drops in a mod's inis, and what that does in game. 3DMigoto reads on after a line it can't
//! take, so the mod loads and most of it works: one toggle does nothing, or every version of a part shows at once. The
//! rules are the loader's own (CommandList.cpp, IniHandler.cpp):
//! - a condition that names a variable no `[Constants]` declares is dropped, so what it guards always happens
//! - an `if` without its `endif` is dropped the same way
//! - a second section with a name the file already has is dropped
//! - a `[Key]` section whose key it can't read does nothing
//! - WWMI and EFMI leave a mod off that names a newer version of them than the one installed
//!
//! Owner: FIXES area.

use super::{oxford, problem, LintCtx, ModIni, Problem, ProblemFix};
use crate::keys::Doc;
use std::collections::{HashMap, HashSet};

/// A section by its live lines (no blank ones, no comments), each with its place in the file.
struct Sec<'a> { name: &'a str, lower: String, head: usize, lines: Vec<(usize, &'a str)> }

/// The file's namespace and its sections, in order.
fn read<'a>(lines: impl Iterator<Item = &'a str>) -> (Option<String>, Vec<Sec<'a>>) {
    let (mut ns, mut out) = (None, Vec::<Sec>::new());
    for (i, raw) in lines.enumerate() {
        let t = raw.trim();
        if t.is_empty() || t.starts_with(';') || crate::live::is_list(t) { continue; }
        if let Some(rest) = t.strip_prefix('[') {
            let name = rest.find(']').map_or(rest, |e| &rest[..e]).trim();
            out.push(Sec { name, lower: name.to_lowercase(), head: i, lines: Vec::new() });
        } else if let Some(s) = out.last_mut() {
            s.lines.push((i, raw));
        } else if let Some((k, v)) = t.split_once('=') {
            if k.trim().eq_ignore_ascii_case("namespace") { ns = Some(super::norm_ns(v)); }
        }
    }
    (ns, out)
}

/// The `$name`s in a line, lowercased. One in another namespace (`$\WWMIv1\mod_id`) is the loader's or another mod's.
pub(crate) fn vars(line: &str) -> Vec<String> {
    let low = line.to_ascii_lowercase();
    low.match_indices('$').filter_map(|(i, _)| {
        let name: String = low[i + 1..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        (!name.is_empty() && !low[i + 1 + name.len()..].starts_with('\\')).then(|| format!("${name}"))
    }).collect()
}

/// What an `if`, `elif` or `else if` line asks.
fn asks(line: &str) -> Option<&str> {
    let t = line.trim();
    ["if ", "elif ", "else if ", "if(", "if!"].iter().find(|p| super::starts_with_ci(t, p)).map(|p| &t[p.trim_end_matches(['(', '!']).len()..])
}

/// `global persist $x = 0` as (name, value): the loader takes it only when the value is one plain number, or none.
pub(crate) fn declares(line: &str) -> Option<(String, Option<&str>)> {
    let (left, value) = match line.split_once('=') { Some((l, v)) => (l, Some(v.trim())), None => (line, None) };
    let mut words = left.split_whitespace().map(str::to_ascii_lowercase);
    let name = words.next_back().filter(|n| n.starts_with('$'))?;
    let flags: Vec<String> = words.collect();
    (flags.iter().any(|f| f == "global") && flags.iter().all(|f| f == "global" || f == "persist")).then_some((name, value.filter(|v| !v.is_empty())))
}

fn runs_commands(lower: &str) -> bool {
    ["textureoverride", "shaderoverride", "customshader", "commandlist"].iter().any(|p| lower.starts_with(p)) || lower == "present"
}

/// The exporter template's "mod by" popup: loaders with warnings off never show it, and nothing else depends on it.
fn popup(lower: &str) -> bool { lower == "commandlistcreditinfo" }

/// A variable conditions ask about that nothing declares, and what it should start at.
#[derive(Debug, Clone, PartialEq)]
struct Undeclared { name: String, start: String, saved: bool }

/// Per file (by index): the variables its conditions ask about that no file of its namespace declares.
fn undeclared(files: &[(usize, Option<String>, Vec<Sec>)], loader: &HashSet<String>) -> Vec<(usize, Vec<Undeclared>)> {
    let mut known: HashMap<Option<&String>, HashSet<String>> = HashMap::new();
    // what a key steps through starts at its first value, and is saved like the file's other toggles
    let mut keyed: HashMap<(Option<&String>, String), String> = HashMap::new();
    let mut half: HashMap<(Option<&String>, String), String> = HashMap::new();
    let mut persists: HashSet<Option<&String>> = HashSet::new();
    // a file without a namespace is one of its own
    let own: Vec<String> = files.iter().map(|(i, ..)| format!("\\{i}")).collect();
    let space = |n: usize| files[n].1.as_ref().or(own.get(n));
    for (n, (_, _, secs)) in files.iter().enumerate() {
        for s in secs {
            for (_, l) in &s.lines {
                if s.lower == "constants" {
                    let Some((name, value)) = declares(l) else { continue };
                    if value.is_none_or(|v| v.parse::<f32>().is_ok()) {
                        if l.to_ascii_lowercase().contains("persist") { persists.insert(space(n)); }
                        known.entry(space(n)).or_default().insert(name);
                    } else if let Some(num) = value.map(|v| v.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect::<String>()).filter(|v| v.parse::<f32>().is_ok()) {
                        half.insert((space(n), name), num);
                    }
                } else if s.lower.starts_with("key") {
                    let Some((k, v)) = l.split_once('=') else { continue };
                    let (k, first) = (k.trim().to_ascii_lowercase(), v.split(',').map(str::trim).find(|v| !v.is_empty()).unwrap_or("0"));
                    if k.starts_with('$') && first.parse::<f32>().is_ok() { keyed.entry((space(n), k)).or_insert_with(|| first.to_string()); }
                }
            }
        }
    }
    files.iter().enumerate().filter_map(|(n, (i, _, secs))| {
        let mut out: Vec<Undeclared> = Vec::new();
        for s in secs.iter().filter(|s| runs_commands(&s.lower) && !popup(&s.lower)) {
            let mut local: HashSet<String> = HashSet::new();
            for (_, l) in &s.lines {
                let low = l.trim().to_ascii_lowercase();
                if low.trim_start_matches("pre ").trim_start_matches("post ").starts_with("local ") { local.extend(vars(l).into_iter().take(1)); }
                for v in asks(l).map(vars).unwrap_or_default() {
                    // $pool...: the loader's own pools
                    if v.starts_with("$pool") || v == "$creditinfo" || local.contains(&v) || loader.contains(&v) || out.iter().any(|u| u.name == v)
                        || known.get(&space(n)).is_some_and(|k| k.contains(&v)) { continue; }
                    let at = (space(n), v);
                    let start = keyed.get(&at).or(half.get(&at)).cloned()
                        // a switch for one drawn piece ("$draw_component_3_hat") starts on, as exporters write it
                        .unwrap_or_else(|| if at.1.starts_with("$draw_") { "1".into() } else { "0".into() });
                    out.push(Undeclared { saved: keyed.contains_key(&at) && persists.contains(&at.0), name: at.1, start });
                }
            }
        }
        (!out.is_empty()).then_some((*i, out))
    }).collect()
}

/// An `if` nobody closes: its section, and the line its `endif` belongs above when the indentation or a body of one line
/// says so.
struct Open { sec: String, before: Option<usize> }

fn open_ifs(secs: &[Sec], lines: &[&str]) -> Vec<Open> {
    let indent = |l: &str| l.chars().take_while(|c| c.is_whitespace()).map(|c| if c == '\t' { 4 } else { 1 }).sum::<usize>();
    secs.iter().filter(|s| runs_commands(&s.lower) && !popup(&s.lower)).filter_map(|s| {
        let mut open: Vec<usize> = Vec::new();
        for (n, (_, l)) in s.lines.iter().enumerate() {
            let low = l.trim().to_ascii_lowercase();
            if low.starts_with("if ") || low.starts_with("if(") || low.starts_with("if!") { open.push(n); } else if low == "endif" { open.pop(); }
        }
        let &[at] = open.as_slice() else { return (!open.is_empty()).then(|| Open { sec: s.name.to_string(), before: None }) };
        let body = &s.lines[at + 1..];
        let last = s.lines.last().map(|(i, _)| i + 1);
        let own = indent(lines[s.lines[at].0]);
        let before = match body {
            [] => None,
            [_] => last,
            // an indented body ends where the indentation does
            [(_, first), ..] if indent(first) > own => body.iter().find(|(_, l)| indent(l) <= own && !matches!(l.trim().to_ascii_lowercase().split_whitespace().next(), Some("else" | "elif"))).map(|(i, _)| *i).or(last),
            _ => None,
        };
        Some(Open { sec: s.name.to_string(), before })
    }).collect()
}

/// Sections the loader drops because the file has one of that name already: (name, where it starts), for the kinds where
/// that loses something the mod meant: a texture or part of another hash, a key of its own.
fn seconds<'a>(secs: &'a [Sec]) -> Vec<(&'a str, usize)> {
    let mut first: HashMap<&str, &Sec> = HashMap::new();
    let of = |s: &Sec, key: &str| s.lines.iter().find_map(|(_, l)| l.split_once('=').filter(|(k, _)| k.trim().eq_ignore_ascii_case(key)).map(|(_, v)| v.trim().to_ascii_lowercase()));
    secs.iter().filter(|s| s.lower.starts_with("textureoverride") || s.lower.starts_with("key")).filter_map(|s| {
        let Some(one) = first.get(s.lower.as_str()) else { first.insert(&s.lower, s); return None };
        let what = if s.lower.starts_with("key") { "key" } else { "hash" };
        let (a, b) = (of(one, what), of(s, what));
        (b.is_some() && a != b).then_some((s.name, s.head))
    }).collect()
}

/// `[Key]` sections with key lines the loader can't read, none of them good: (section, the key as written).
fn bad_keys<'a>(secs: &'a [Sec]) -> Vec<(&'a str, String)> {
    secs.iter().filter(|s| s.lower.starts_with("key")).filter_map(|s| {
        let keys: Vec<&str> = s.lines.iter().filter_map(|(_, l)| l.split_once('=')).filter(|(k, v)| k.trim().eq_ignore_ascii_case("key") && !v.trim().is_empty()).map(|(_, v)| v.trim()).collect();
        (!keys.is_empty() && !keys.iter().any(|k| crate::keys::readable(k))).then(|| (s.name, keys[0].to_string()))
    }).collect()
}

/// The version of WWMI or EFMI a mod asks for: ("wwmi", "1.22").
fn wants(secs: &[Sec]) -> Option<(&'static str, String)> {
    secs.iter().filter(|s| s.lower == "constants").flat_map(|s| &s.lines).find_map(|(_, l)| {
        let (name, value) = declares(l)?;
        let pack = match name.as_str() { "$required_wwmi_version" => "wwmi", "$required_efmi_version" => "efmi", _ => return None };
        Some((pack, value?.to_string()))
    })
}

/// 1.22 as its authors write it: 1.2.2.
fn dotted(v: &str) -> String {
    let (major, rest) = v.split_once('.').unwrap_or((v, ""));
    let mut d = rest.chars();
    format!("{major}.{}.{}", d.next().unwrap_or('0'), d.next().unwrap_or('0'))
}

fn code(names: &[&str], max: usize) -> String { oxford(&names.iter().map(|n| format!("[{n}]")).collect::<Vec<_>>(), max) }

/// `skip`: the inis that say what another one says (copies.rs).
pub(super) fn lint(inis: &[ModIni], skip: &dyn Fn(usize) -> bool, ctx: &LintCtx, out: &mut Vec<Problem>) {
    let mut files: Vec<(usize, Option<String>, Vec<Sec>)> = Vec::new();
    for (i, m) in inis.iter().enumerate().filter(|(i, m)| m.parsed.is_ok() && !skip(*i)) {
        let (ns, secs) = read(m.text.split('\n'));
        files.push((i, ns, secs));
    }
    let fix = |kind: &str, rel: &str| ProblemFix { kind: kind.into(), ini: Some(rel.to_string()), inis: vec![rel.to_string()], ..Default::default() };
    for (_, _, secs) in &files {
        let Some((pack, want)) = wants(secs) else { continue };
        let Some(have) = ctx.pack_version(pack) else { continue };
        let (Ok(w), Ok(h)) = (want.parse::<f32>(), have.parse::<f32>()) else { continue };
        if w <= h + 0.0001 { continue; }
        let name = pack.to_uppercase();
        let mut p = problem("old_loader", "bad", None, format!("The mod needs {name} {} or newer. Yours is {}, so {name} leaves the mod off", dotted(&want), dotted(&have)));
        p.fix = Some(ProblemFix { kind: "loader".into(), to: Some(name), ..Default::default() });
        out.push(p);
        break;
    }
    for (i, list) in undeclared(&files, ctx.loader_vars()) {
        let rel = &inis[i].rel;
        let names: Vec<&str> = list.iter().map(|u| u.name.as_str()).collect();
        let mut p = problem("undeclared", "warn", Some(rel), format!(
            "{rel} asks about {}, which nothing in the mod sets up. The loader skips those lines, so a toggle may do nothing or a hidden part may show", oxford(&names, 3)));
        p.fix = Some(fix("declare", rel));
        out.push(p);
    }
    let taken: Vec<&str> = files.iter().flat_map(|(_, _, secs)| secs).filter(|s| s.lower.starts_with("key")).flat_map(|s| &s.lines).filter_map(|(_, l)| l.split_once('='))
        .filter(|(k, v)| (k.trim().eq_ignore_ascii_case("key") || k.trim().eq_ignore_ascii_case("back")) && crate::keys::readable(v)).map(|(_, v)| v.trim()).collect();
    for (i, _, secs) in &files {
        let (m, rel) = (&inis[*i], &inis[*i].rel);
        let lines: Vec<&str> = m.text.split('\n').collect();
        let open = open_ifs(secs, &lines);
        if !open.is_empty() {
            let names: Vec<&str> = open.iter().map(|o| o.sec.as_str()).collect();
            let mut p = problem("open_if", "warn", Some(rel), format!(
                "{} in {rel} {} an if that never ends, so the loader ignores the condition and hidden parts show", code(&names, 3), if names.len() == 1 { "has" } else { "each have" }));
            if open.iter().all(|o| o.before.is_some()) { p.fix = Some(fix("endif", rel)); }
            out.push(p);
        }
        let twice = seconds(secs);
        if !twice.is_empty() {
            let names: Vec<&str> = twice.iter().map(|(n, _)| *n).collect();
            let mut p = problem("second_section", "warn", Some(rel), format!(
                "{} {} in {rel} more than once. The loader only reads the first, so a part or a toggle of the mod is missing", code(&names, 3), if names.len() == 1 { "is" } else { "are" }));
            p.fix = Some(fix("rename", rel));
            out.push(p);
        }
        for (sec, key) in bad_keys(secs) {
            let mut p = problem("bad_key", "warn", Some(rel), format!("[{sec}] in {rel} uses the key \"{key}\", which the loader can't read, so the toggle does nothing"));
            // a key another toggle of the mod has is no help: then the player picks one
            let to = crate::keys::meant(&key).filter(|to| !taken.iter().any(|t| crate::keys::same_press(t, to)));
            p.fix = Some(ProblemFix { from: Some(key), to, inis: vec![sec.to_string()], ..fix("key", rel) });
            out.push(p);
        }
    }
}

/// `declare`, `endif` or `rename` made in one file's lines. False: nothing to do any more.
pub(super) fn repair(kind: &str, inis: &[ModIni], ctx: &LintCtx, rel: &str, doc: &mut Doc) -> bool {
    match kind {
        "declare" => {
            let files: Vec<(usize, Option<String>, Vec<Sec>)> = inis.iter().enumerate().filter(|(_, m)| m.parsed.is_ok())
                .map(|(i, m)| { let (ns, secs) = read(m.text.split('\n')); (i, ns, secs) }).collect();
            let Some((_, list)) = undeclared(&files, ctx.loader_vars()).into_iter().find(|(i, _)| inis[*i].rel.eq_ignore_ascii_case(rel)) else { return false };
            let (_, secs) = read(doc.lines.iter().map(String::as_str));
            let new: Vec<String> = std::iter::once("; set up by gachamod: the mod asks about these and never declares them".to_string())
                .chain(list.iter().map(|u| format!("global {}{} = {}", if u.saved { "persist " } else { "" }, u.name, u.start))).collect();
            let at = secs.iter().find(|s| s.lower == "constants").map(|s| s.head + 1);
            let first = secs.first().map_or(doc.lines.len(), |s| s.head);
            drop(secs);
            match at {
                Some(at) => for (n, l) in new.into_iter().enumerate() { doc.insert(at + n, l); },
                None => for (n, l) in std::iter::once("[Constants]".to_string()).chain(new).chain(std::iter::once(String::new())).enumerate() { doc.insert(first + n, l); },
            }
            true
        }
        "endif" => {
            let (_, secs) = read(doc.lines.iter().map(String::as_str));
            let lines: Vec<&str> = doc.lines.iter().map(String::as_str).collect();
            let mut at: Vec<(usize, String)> = open_ifs(&secs, &lines).into_iter().filter_map(|o| {
                let before = o.before?;
                let s = secs.iter().find(|s| s.name == o.sec && s.lines.iter().any(|(i, _)| i + 1 == before || *i == before))?;
                let own = s.lines.iter().find(|(_, l)| l.trim().to_ascii_lowercase().starts_with("if")).map(|(_, l)| l.chars().take_while(|c| c.is_whitespace()).collect::<String>()).unwrap_or_default();
                Some((before, format!("{own}endif")))
            }).collect();
            if at.is_empty() { return false; }
            at.sort_by_key(|(i, _)| std::cmp::Reverse(*i));
            for (i, l) in at { doc.insert(i, l); }
            true
        }
        "rename" => {
            let (_, secs) = read(doc.lines.iter().map(String::as_str));
            let mut taken: HashSet<String> = secs.iter().map(|s| s.lower.clone()).collect();
            let todo: Vec<(usize, String)> = seconds(&secs).into_iter().map(|(name, head)| {
                let mut n = 2;
                while !taken.insert(format!("{name}_{n}").to_lowercase()) { n += 1; }
                (head, format!("[{name}_{n}]"))
            }).collect();
            if todo.is_empty() { return false; }
            for (i, l) in todo { doc.lines[i] = l; }
            true
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(files: &[(&str, &str)], loader: &[(&str, &str)]) -> (std::path::PathBuf, std::path::PathBuf) {
        let root = std::env::temp_dir().join(format!("gachamod-refused-{}", crate::library::new_id()));
        let dir = root.join("Mods").join("M");
        std::fs::create_dir_all(&dir).unwrap();
        for (n, t) in loader {
            let p = root.join(n);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, t).unwrap();
        }
        for (n, t) in files { std::fs::write(dir.join(n), t).unwrap(); }
        (root, dir)
    }
    fn found(files: &[(&str, &str)], loader: &[(&str, &str)]) -> Vec<(String, String, Option<String>)> {
        let (root, dir) = at(files, loader);
        let mut out = Vec::new();
        lint(&super::super::read_mod(&dir), &|_| false, &LintCtx::new(Some(root.clone()), Some(root.join("Mods")), false), &mut out);
        let _ = std::fs::remove_dir_all(root);
        out.into_iter().map(|p| (p.kind, p.detail, p.fix.map(|f| f.kind))).collect()
    }
    fn repaired(kind: &str, text: &str) -> String {
        let (root, dir) = at(&[("mod.ini", text)], &[]);
        let mut doc = Doc::from_bytes(text.as_bytes());
        assert!(repair(kind, &super::super::read_mod(&dir), &LintCtx::new(Some(root.clone()), None, false), "mod.ini", &mut doc));
        let _ = std::fs::remove_dir_all(root);
        String::from_utf8(doc.to_bytes()).unwrap()
    }

    /// A mod's keys changed nothing and both versions of its skirt showed: the file asks about two variables its
    /// [Constants] lost, and the loader drops the lines that do.
    #[test]
    fn a_condition_on_a_variable_nobody_declares() {
        let text = "[Constants]\r\nglobal persist $hat = 0\r\nglobal $speed = 2 ; lower is faster\r\n[KeySkirt]\r\nkey = VK_F6\r\ntype = cycle\r\n$skirt = 1,0\r\n\
                    [TextureOverrideBody]\r\nhash = 11223344\r\nif $skirt == 1 && $hat == 0\r\ndrawindexed = 30, 0, 0\r\nelse if $speed > 1\r\ndrawindexed = 60, 30, 0\r\nendif\r\nlocal $n = 1\r\nif $n && $poolState_lod && $\\WWMIv1\\mod_id && $draw_component_1_bow\r\nendif\r\n";
        let got = found(&[("mod.ini", text)], &[]);
        assert_eq!(got, [("undeclared".to_string(),
            "mod.ini asks about $skirt, $speed, and $draw_component_1_bow, which nothing in the mod sets up. The loader skips those lines, so a toggle may do nothing or a hidden part may show".to_string(), Some("declare".to_string()))]);
        let out = repaired("declare", text);
        // the key's first value, the number before the comment the loader can't take, and on for a drawn piece
        assert!(out.starts_with("[Constants]\r\n; set up by gachamod: the mod asks about these and never declares them\r\nglobal persist $skirt = 1\r\nglobal $speed = 2\r\nglobal $draw_component_1_bow = 1\r\nglobal persist $hat = 0\r\n"), "{out}");
        assert!(found(&[("mod.ini", &out)], &[]).is_empty());
        // no [Constants] at all: it gets one, above the first section
        assert_eq!(repaired("declare", "; a mod\n[TextureOverrideA]\nhash = 11223344\nif $x == 0\nhandling = skip\nendif\n"),
            "; a mod\n[Constants]\n; set up by gachamod: the mod asks about these and never declares them\nglobal $x = 0\n\n[TextureOverrideA]\nhash = 11223344\nif $x == 0\nhandling = skip\nendif\n");
    }

    #[test]
    fn what_another_file_or_the_loader_declares_is_fine() {
        // two files of one namespace share their variables, two without one don't
        let a = ("a.ini", "namespace = Me\n[Constants]\nglobal $x = 0\n");
        assert!(found(&[a, ("b.ini", "namespace = me\n[Present]\nif $x == 1\nendif\n")], &[]).is_empty());
        assert_eq!(found(&[a, ("b.ini", "[Present]\nif $x == 1\nendif\n")], &[]).len(), 1);
        // the loader's own d3dx.ini declares some for everybody
        assert!(found(&[("b.ini", "[Present]\nif $costume_mods\nendif\n")], &[("d3dx.ini", "[Constants]\nglobal $costume_mods = 1\n")]).is_empty());
        // the exporters' "mod by" popup is nobody's problem
        assert!(found(&[("b.ini", "[CommandListCreditInfo]\nif $creditinfo == 0\nif $z\n")], &[]).is_empty());
    }

    /// The legs of a mod only showed with its third toggle: an `if` in the body's section has no `endif`.
    #[test]
    fn an_if_nobody_closes() {
        let got = found(&[("mod.ini", "[Constants]\nglobal $a = 0\n[TextureOverrideBody]\nhash = 11223344\nif $a == 0\nib = ResourceA\ndrawindexed = 3, 0, 0\n[ResourceA]\nfilename = a.ib\n")], &[]);
        assert_eq!(got, [("open_if".to_string(), "[TextureOverrideBody] in mod.ini has an if that never ends, so the loader ignores the condition and hidden parts show".to_string(), None)]);
        // where the body ends is plain from one line, or from how it is indented
        assert_eq!(repaired("endif", "[TextureOverrideT]\nhash = 1\nif $a\nthis = ResourceT\n\n[ResourceT]\n"), "[TextureOverrideT]\nhash = 1\nif $a\nthis = ResourceT\nendif\n\n[ResourceT]\n");
        assert_eq!(repaired("endif", "[TextureOverrideT]\n  if $a\n    ib = null\n    if $b\n      handling = skip\n    endif\n  else\n    ib = ResourceB\n  drawindexed = auto\n"),
            "[TextureOverrideT]\n  if $a\n    ib = null\n    if $b\n      handling = skip\n    endif\n  else\n    ib = ResourceB\n  endif\n  drawindexed = auto\n");
        // one too many does nothing
        assert!(found(&[("mod.ini", "[Constants]\nglobal $a = 0\n[TextureOverrideT]\nhash = 1\nif $a\nendif\nendif\n")], &[]).is_empty());
    }

    #[test]
    fn a_second_section_of_one_name() {
        let text = "[TextureOverrideBody]\nhash = 11223344\nhandling = skip\n[KeyHat]\nkey = 1\n$h = 0,1\n[TextureOverrideBody]\nhash = 55667788\nhandling = skip\n[keyhat]\nkey = 2\n$h = 0,1\n\
                    [TextureOverrideSame]\nhash = 99aabbcc\n[TextureOverrideSame]\nhash = 99aabbcc\n[ResourceA]\n[ResourceA]\n";
        let got = found(&[("mod.ini", text)], &[]);
        assert_eq!(got, [("second_section".to_string(), "[TextureOverrideBody] and [keyhat] are in mod.ini more than once. The loader only reads the first, so a part or a toggle of the mod is missing".to_string(), Some("rename".to_string()))]);
        let out = repaired("rename", text);
        assert!(out.contains("[TextureOverrideBody_2]\nhash = 55667788") && out.contains("[keyhat_2]\nkey = 2") && out.matches("[TextureOverrideSame]").count() == 2, "{out}");
    }

    #[test]
    fn a_key_the_loader_cant_read() {
        let key = |k: &str| found(&[("mod.ini", &format!("[KeySwap]\nkey = {k}\n$x = 0,1\n"))], &[]);
        assert_eq!(key("ALT+1"), [("bad_key".to_string(), "[KeySwap] in mod.ini uses the key \"ALT+1\", which the loader can't read, so the toggle does nothing".to_string(), Some("key".to_string()))]);
        assert_eq!(key("num 1").len(), 1);
        for ok in ["VK_F6", "no_modifiers NO_VK_LWIN x", "ctrl alt VK_NUMPAD1", "XB_LEFT_TRIGGER", "0x41", "/", "no_tab VK_UP"] { assert!(key(ok).is_empty(), "{ok}"); }
        // what was meant, unless another toggle of the mod has that key already
        let to = |text: &str| {
            let (root, dir) = at(&[("mod.ini", text)], &[]);
            let mut out = Vec::new();
            lint(&super::super::read_mod(&dir), &|_| false, &LintCtx::new(Some(root.clone()), Some(root.join("Mods")), false), &mut out);
            let _ = std::fs::remove_dir_all(root);
            let f = out.into_iter().find(|p| p.kind == "bad_key").unwrap().fix.unwrap();
            (f.from.unwrap(), f.inis, f.to)
        };
        assert_eq!(to("[KeySwap]\nkey = ]\n$x = 0,1\n[KeyBracelet]\nkey = _\n$y = 0,1\n"), ("_".to_string(), vec!["KeyBracelet".to_string()], Some("VK_OEM_MINUS".to_string())));
        assert_eq!(to("[KeySwap]\nkey = -\n$x = 0,1\n[KeyBracelet]\nkey = _\n$y = 0,1\n").2, None);
        assert_eq!(to("[KeyBracelet]\nkey = the big one\n$y = 0,1\n").2, None);
        // a pad button beside a bad key still works
        assert!(found(&[("mod.ini", "[KeySwap]\nkey = ALT+1\nkey = XB_A\n")], &[]).is_empty());
    }

    /// WWMI and EFMI compare the version a mod was made with to their own, and leave the mod off when theirs is older.
    #[test]
    fn a_mod_made_for_a_newer_wwmi() {
        let have = |v: &str| vec![("Core/WWMI/WuWa-Model-Importer.ini".to_string(), format!("namespace=WWMIv1\n[Constants]\nglobal $wwmi_version = {v}\n"))];
        let of = |v: &str, want: &str| {
            let l = have(v);
            found(&[("mod.ini", &format!("[Constants]\nglobal $required_wwmi_version = {want}\n"))], &l.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect::<Vec<_>>())
        };
        assert_eq!(of("1.10", "1.22"), [("old_loader".to_string(), "The mod needs WWMI 1.2.2 or newer. Yours is 1.1.0, so WWMI leaves the mod off".to_string(), Some("loader".to_string()))]);
        assert!(of("1.22", "1.22").is_empty() && of("1.22", "0.70").is_empty());
        assert!(found(&[("mod.ini", "[Constants]\nglobal $required_wwmi_version = 9.00\n")], &[]).is_empty(), "no WWMI to compare with");
    }
}
