//! How the loader reads the `if`, `else` and `endif` lines of a section (CommandList.cpp, `ParseCommandListFlowControl` and
//! `_ParseEndIfCommand`; IniHandler.cpp, `ParseIniStream`), so far as a gate around the section depends on it:
//! - a line counts without the spaces and tabs around it. `endif ; end`, `elseif $a == 1` and `if($a)` steer nothing.
//! - an `if` or `else if` it can't read isn't there: a variable nothing declares, a lone `=`, half a comparison. The `else`
//!   and `endif` that belong to it are left over.
//! - an `else` without an `if` isn't there either. An `else if` without one starts an `if` of its own, but only for what
//!   runs before the draw: for `post` lines its condition doesn't count.
//! - an `endif` that closes nothing is skipped, and an `if` without its `endif` isn't there, so what it guards always runs.
//!
//! Inside a gate's own `if` all of these would mean something else, so `wrap` leaves such a section's lines together in a
//! command list, where the loader reads them as it does without the gate.

use crate::ini::refused::{declares, vars};
use std::collections::{HashMap, HashSet};

#[derive(Debug, PartialEq)]
pub(super) enum Flow {
    /// Every `if` has its `endif` and every `else` its `if`.
    Even,
    /// That, and an `endif` too many at each of these places.
    Extra(HashSet<usize>),
    /// Anything else. `open`: an `if` or a chain of `else if`s has no `endif`.
    Odd { open: bool },
}

/// The variables an ini can ask about by their bare name.
pub(super) struct Known<'a> { own: HashSet<String>, loader: &'a HashSet<String> }

/// `Known` for each of a mod's inis: what the files of its namespace declare, and the loader's own (`loader`).
pub(super) fn known<'a, 't>(texts: impl Iterator<Item = &'t str>, loader: &'a HashSet<String>) -> Vec<Known<'a>> {
    let mut by: HashMap<String, HashSet<String>> = HashMap::new();
    let spaces: Vec<String> = texts.enumerate().map(|(n, text)| {
        // a file without a namespace is one of its own
        let mut space = format!("\\{n}");
        let (mut head, mut constants, mut names) = (true, false, HashSet::new());
        for l in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with(';')) {
            if l.starts_with('[') {
                (head, constants) = (false, super::header(l).is_some_and(|h| h == "constants"));
            } else if head {
                if super::line_key(l).as_deref() == Some("namespace") { space = crate::ini::norm_ns(super::value(l)); }
            } else if constants {
                if let Some((name, v)) = declares(l) { if v.is_none_or(|v| v.parse::<f32>().is_ok()) { names.insert(name); } }
            }
        }
        by.entry(space.clone()).or_default().extend(names);
        space
    }).collect();
    spaces.iter().map(|s| Known { own: by.get(s).cloned().unwrap_or_default(), loader }).collect()
}

/// `known` None: nothing is known about the mod's variables, so every one counts as declared.
pub(super) fn of(body: &[&str], known: Option<&Known>) -> Flow {
    let (mut open, mut odd, mut extra) = (0, false, HashSet::new());
    // a `local` is there up to the end of the branch it is made in
    let mut locals: Vec<HashSet<String>> = vec![HashSet::new()];
    for (j, l) in body.iter().enumerate() {
        let t = l.trim_end_matches(['\r', '\n']).trim_matches([' ', '\t']).to_ascii_lowercase();
        if t.starts_with(';') { continue; }
        if ["local ", "pre local ", "post local "].iter().any(|p| t.starts_with(p)) {
            if let Some(l) = locals.last_mut() { l.extend(vars(&t).into_iter().take(1)); }
            continue;
        }
        let (ask, chain) = match t.strip_prefix("if ") {
            Some(c) => (Some(c), false),
            None => (t.strip_prefix("elif ").or_else(|| t.strip_prefix("else if ")), true),
        };
        match (ask, t.as_str()) {
            (Some(c), _) if refuses(c, known, &locals) => odd = true,
            (Some(_), _) if !chain => { open += 1; locals.push(HashSet::new()); }
            (Some(_), _) | (None, "else") => {
                odd |= open == 0;
                if chain && ask.is_some() { open = open.max(1); }
                if let Some(l) = locals.last_mut() { l.clear(); }
            }
            (None, "endif") if open == 0 => { extra.insert(j); }
            (None, "endif") => { open -= 1; if locals.len() > 1 { locals.pop(); } }
            _ => {}
        }
    }
    if odd || open > 0 { Flow::Odd { open: open > 0 } } else if extra.is_empty() { Flow::Even } else { Flow::Extra(extra) }
}

/// The loader can't read this condition, in small letters. What the text alone doesn't say counts as readable: another
/// mod's variable, a word it may know.
fn refuses(ask: &str, known: Option<&Known>, locals: &[HashSet<String>]) -> bool {
    if let Some(k) = known {
        if vars(ask).iter().any(|v| !v.starts_with("$pool") && !locals.iter().any(|l| l.contains(v)) && !k.own.contains(v) && !k.loader.contains(v)) { return true; }
    }
    // names with a path can have spaces and signs in them
    if ask.contains(['\\', '[', '@', '#']) || ask.contains("->") { return false; }
    const TWO: [&str; 12] = ["===", "!==", "<<", ">>", "==", "!=", "//", "<=", ">=", "&&", "||", "**"];
    let (mut rest, mut value, mut depth) = (ask, false, 0);
    loop {
        rest = rest.trim_start_matches([' ', '\t']);
        let Some(c) = rest.chars().next() else { return !value || depth > 0 };
        if let Some(op) = TWO.iter().find(|o| rest.starts_with(**o)) {
            if !value { return true; }
            (rest, value) = (&rest[op.len()..], false);
            continue;
        }
        if "()!~&|^*/%+-<>".contains(c) {
            match c {
                '(' if value => return true,
                '(' => depth += 1,
                ')' if !value || depth == 0 => return true,
                ')' => depth -= 1,
                '!' | '~' if value => return true,
                '!' | '~' | '+' | '-' => value = false,
                _ if !value => return true,
                _ => value = false,
            }
            rest = &rest[1..];
            continue;
        }
        let end = rest.char_indices().skip(1).find(|(_, c)| " \t()!~&|^*/%+-<>=$;,:?\"'{}".contains(*c)).map_or(rest.len(), |(i, _)| i);
        if value || "=;,:?\"'{}".contains(c) { return true; }
        // `abs(`: what follows is what it is asked of
        if rest[end..].starts_with('(') { rest = &rest[end..]; continue; }
        (rest, value) = (&rest[end..], true);
    }
}

/// A section played through as the loader does it (CommandList.cpp): what runs before and after the draw, in order.
#[cfg(test)]
pub(super) mod play {
    use crate::live::{authors, header, line_key, setting, shared, LIST, RAISE};
    use std::collections::{BTreeMap, HashMap};

    /// `done`, `yes` and `no` are for the list before the draw and the one after it.
    enum Node { Line(String), Else, If { ask: String, chain: bool, done: [bool; 2], yes: [Vec<usize>; 2], no: [Vec<usize>; 2] } }

    #[derive(Default)]
    struct Lists { nodes: Vec<Node>, at: [Vec<usize>; 2] }

    /// `gate`: the mod is the one picked. `truth`: what a condition comes to. `refused`: the loader can't read it.
    pub struct Rules<'a> { pub gate: bool, pub truth: &'a dyn Fn(&str) -> bool, pub refused: &'a dyn Fn(&str) -> bool }

    fn is_gate(ask: &str) -> bool { ask.starts_with("$\\gachamod\\live\\g") }

    impl Lists {
        fn read(lines: &[String], r: &Rules) -> Lists {
            let mut l = Lists::default();
            for t in lines {
                let (both, only) = ([true, true], |p: usize| [p == 0, p == 1]);
                let ask = t.strip_prefix("if ").map(|c| (c, false)).or_else(|| t.strip_prefix("elif ").or_else(|| t.strip_prefix("else if ")).map(|c| (c, true)));
                if let Some((c, chain)) = ask {
                    let c = c.trim_matches([' ', '\t']);
                    if !is_gate(c) && (r.refused)(c) { continue; }
                    if chain { l.push(Node::Else, both); }
                    l.push(Node::If { ask: c.into(), chain, done: [false; 2], yes: Default::default(), no: Default::default() }, both);
                } else if t == "else" { l.push(Node::Else, both); }
                else if t == "endif" { if l.end(0) { l.end(1); } }
                else if t.contains('=') {
                    let twice = ["run = commandlist", "checktextureoverride", "handling = abort"].iter().any(|p| t.starts_with(p));
                    let which = if t.starts_with("post ") { only(1) } else if twice { both } else { only(0) };
                    l.push(Node::Line(t.clone()), which);
                }
            }
            l
        }
        fn push(&mut self, n: Node, which: [bool; 2]) {
            self.nodes.push(n);
            for p in 0..2 { if which[p] { self.at[p].push(self.nodes.len() - 1); } }
        }
        /// `_ParseEndIfCommand`: what stands after the last `if` that isn't done goes into it, and on to the one before
        /// it for as long as they are `else if`s. False: there is none.
        fn end(&mut self, p: usize) -> bool {
            let mut other = self.at[p].len();
            for i in (0..self.at[p].len()).rev() {
                let n = self.at[p][i];
                match &mut self.nodes[n] {
                    Node::Else => other = i,
                    Node::If { chain, done, yes, no, .. } if !done[p] => {
                        yes[p] = self.at[p][i + 1..other].to_vec();
                        no[p] = self.at[p].get(other + 1..).unwrap_or_default().to_vec();
                        done[p] = true;
                        let on = *chain;
                        self.at[p].truncate(i + 1);
                        return if on { self.end(p) } else { true };
                    }
                    _ => {}
                }
            }
            false
        }
    }

    pub struct File { secs: BTreeMap<String, Vec<String>>, order: Vec<String> }

    impl File {
        pub fn read(text: &str) -> File {
            let mut f = File { secs: BTreeMap::new(), order: Vec::new() };
            let mut cur: Option<String> = None;
            for l in text.split('\n') {
                let t = l.trim_end_matches('\r').trim_matches([' ', '\t']).to_ascii_lowercase();
                if t.is_empty() || t.starts_with(';') { continue; }
                if t.starts_with('[') {
                    let name = header(&t).unwrap_or_default();
                    // a second section of a name is dropped, but for the ones all files share
                    cur = (shared(&name) && !name.starts_with("commandlist") || !f.secs.contains_key(&name)).then(|| name.clone());
                    if !f.secs.contains_key(&name) { f.secs.insert(name.clone(), Vec::new()); f.order.push(name); }
                } else if let Some(s) = cur.as_ref().and_then(|c| f.secs.get_mut(c)) { s.push(t); }
            }
            f
        }

        fn has(name: &str, l: &str) -> bool { line_key(l).is_some_and(|k| setting(name, &k) || k == "uav_byte_stride") }

        fn run(&self, name: &str, r: &Rules, phase: usize, out: &mut Vec<String>, depth: usize) {
            let Some(lines) = self.secs.get(name).filter(|_| depth < 9) else { return };
            let l = Lists::read(&lines.iter().filter(|t| !Self::has(name, t)).cloned().collect::<Vec<_>>(), r);
            self.list(&l, &l.at[phase], r, phase, out, depth);
        }
        fn list(&self, l: &Lists, at: &[usize], r: &Rules, phase: usize, out: &mut Vec<String>, depth: usize) {
            for &n in at {
                match &l.nodes[n] {
                    Node::Line(t) => match t.strip_prefix("run = ").filter(|n| self.secs.contains_key(*n) && n.starts_with("commandlist")) {
                        Some(n) => self.run(n, r, phase, out, depth + 1),
                        None => if !t.contains("\\gachamod\\live\\") { out.push(format!("{}{t}", ["", "after the draw: "][phase])); },
                    },
                    Node::If { ask, done, yes, no, .. } if done[phase] => {
                        let is = if is_gate(ask) { r.gate } else { (r.truth)(ask) };
                        self.list(l, if is { &yes[phase] } else { &no[phase] }, r, phase, out, depth);
                    }
                    _ => {}
                }
            }
        }

        /// What every section that gachamod gates does, by section.
        pub fn all(&self, r: &Rules) -> BTreeMap<String, Vec<String>> {
            self.order.iter().filter(|n| crate::live::draws(n)).map(|n| {
                let mut out = Vec::new();
                for phase in 0..2 { self.run(n, r, phase, &mut out, 0); }
                (n.clone(), out)
            }).collect()
        }

        /// What the loader takes from every such section before anything runs: the first line of each key.
        pub fn settings(&self) -> BTreeMap<String, HashMap<String, String>> {
            self.order.iter().filter(|n| crate::live::draws(n)).map(|n| {
                let mut out = HashMap::new();
                for l in self.secs[n].iter().filter(|l| Self::has(n, l)) { out.entry(line_key(l).unwrap()).or_insert_with(|| l.clone()); }
                (n.clone(), out)
            }).collect()
        }
    }

    /// The author's text and the gated one do the same: picked, whatever the conditions come to, and nothing when not.
    /// Says what differs.
    pub fn same(text: &str, gated: &str, refused: &dyn Fn(&str) -> bool, turns: u32) -> Result<(), String> {
        let (a, b) = (File::read(&authors(text)), File::read(gated));
        for turn in 0..turns {
            // a condition's answer hangs on its words and the turn, so both texts get the same ones
            let truth = |ask: &str| ask.bytes().fold(turn.wrapping_mul(0x9e37_79b9) ^ 0x811c_9dc5, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193)) >> 13 & 1 == 1;
            let (on, off) = (Rules { gate: true, truth: &truth, refused }, Rules { gate: false, truth: &truth, refused });
            let (want, got, closed) = (a.all(&on), b.all(&on), b.all(&off));
            for (n, w) in &want {
                if got.get(n) != Some(w) { return Err(format!("[{n}] picked, turn {turn}:\n{}\ninstead of\n{}", got.get(n).cloned().unwrap_or_default().join("\n"), w.join("\n"))); }
                if closed.get(n).is_none_or(|c| !c.is_empty()) { return Err(format!("[{n}] not picked, turn {turn}:\n{}", closed.get(n).cloned().unwrap_or_default().join("\n"))); }
            }
        }
        let own = |f: &File| { let mut s = f.settings(); for m in s.values_mut() { m.remove("match_priority"); m.remove("allow_duplicate_hash"); m.remove(RAISE); } s };
        if own(&a) != own(&b) { return Err("the settings of a section differ".into()); }
        debug_assert!(!text.contains(LIST));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live::{unwrap, wrap, wrap_gated, Gating, Tells, LIST};

    /// A body whose light map chain is whole and whose material map chain lost its first line, as a published mod has it.
    const BODY: &str = "[TextureOverrideBodyComponent1]\r\nhash = 0011aabb\r\nmatch_first_index = 0\r\nhandling = skip\r\nib = ResourceBodyIB\r\n\
if $T == 0 && $T5 == 0\r\nResource\\ZZMI\\LightMap = ref ResourceL1\r\nelse if $T == 1 && $T5 == 0\r\nResource\\ZZMI\\LightMap = ref ResourceL2\r\nendif\r\n\
Resource\\ZZMI\\MaterialMap = ref ResourceM1\r\nelse if $T == 1 && $T5 == 0\r\nResource\\ZZMI\\MaterialMap = ref ResourceM2\r\n\
else if $T == 2 && $T5 == 0\r\nResource\\ZZMI\\MaterialMap = ref ResourceM3\r\n\r\nendif\r\n\
if $T5 == 1\r\nResource\\ZZMI\\MaterialMap = ref ResourceM4\r\nendif\r\nrun = CommandList\\ZZMI\\SetTextures\r\n\r\n\
if $top == 0\r\n  ; [mesh:top] [vertex_count:20]\r\n  drawindexed = 30,0,0\r\nendif\r\ndrawindexed = 60,30,0\r\n\r\n";

    fn sec(body: &str) -> String { format!("[TextureOverrideBody]\nhash = 0011aabb\n{body}\n[TextureOverrideHair]\nhash = 22\nib = H\n") }
    fn none(_: &str) -> bool { false }

    /// Gated, it does what it does alone and nothing when another skin is picked, whatever its conditions come to; and
    /// the author's file comes back to the byte.
    fn holds(text: &str, known: Option<&Known>, refused: &dyn Fn(&str) -> bool) -> String {
        let gating = Gating { group: 4, slot: 10, parent: None, seen: Some(4) };
        let once = |t: &str| wrap_gated(t, gating, &HashMap::new(), &Tells { all: false, by: None }, known).unwrap().unwrap();
        let w = once(text);
        play::same(text, &w, refused, 64).unwrap_or_else(|e| panic!("{e}\n---\n{w}"));
        assert_eq!(unwrap(&w), text);
        assert_eq!(once(&w), w, "a scan finds nothing to do");
        w
    }

    #[test]
    fn a_chain_that_lost_its_if_keeps_the_body_on_screen() {
        let w = holds(BODY, None, &none);
        assert!(w.starts_with("[TextureOverrideBodyComponent1]\r\nhash = 0011aabb\r\nmatch_first_index = 0\r\n; gachamod:begin\r\nrun = CommandList\\gachamod\\live\\Seen4\r\n\
if $\\gachamod\\live\\g4 == 10\r\n; gachamod:added\r\nrun = CommandListGachamod_"), "{w}");
        // both draws, alone and picked
        let r = play::Rules { gate: true, truth: &|c| c.contains("$top == 0"), refused: &none };
        for t in [BODY, &w] { assert_eq!(play::File::read(t).all(&r)["textureoverridebodycomponent1"].iter().filter(|l| l.starts_with("drawindexed")).count(), 2, "{t}"); }
    }

    #[test]
    fn a_file_gated_wrongly_before_is_gated_again_from_the_authors_lines() {
        // as 1.0.0-alpha.3 left it: the chain became the gate's own else
        let (head, rest) = BODY.split_once("handling = skip").unwrap();
        let (one, two) = rest.split_once("ResourceM3\r\n\r\nendif\r\n").unwrap();
        let old = format!("{head}; gachamod:begin\r\nrun = CommandList\\gachamod\\live\\Seen4\r\nif $\\gachamod\\live\\g4 == 10\r\nhandling = skip{one}ResourceM3\r\n\r\n\
; gachamod:was endif\r\n; this endif closes no if, so the loader skips it\r\n{}endif\r\n; gachamod:end\r\n\r\n", two.strip_suffix("\r\n").unwrap());
        assert_eq!(unwrap(&old), BODY);
        assert!(play::same(BODY, &old, &none, 64).is_err());
        let now = wrap(&old, 4, 10).unwrap().unwrap();
        assert_eq!(now, wrap(BODY, 4, 10).unwrap().unwrap());
        assert!(now != old && play::same(BODY, &now, &none, 64).is_ok());
    }

    #[test]
    fn every_kind_of_slip_does_what_it_does_alone() {
        for body in [
            // at the top, behind an endif, behind another chain, and one that never ends
            "else if $a == 1\nib = A\nendif\ndrawindexed = 3, 0, 0\n",
            "if $a == 1\nib = A\nendif\nelif $a == 2\nib = B\nelse\nib = C\nendif\ndrawindexed = 3, 0, 0\n",
            "elif $a == 1\nib = A\nendif\nelif $a == 2\nib = B\nendif\ndrawindexed = 3, 0, 0\n",
            "else if $a == 1\nib = A\nelse if $a == 2\nib = B\ndrawindexed = 3, 0, 0\n",
            // what runs after the draw doesn't ask the chain
            "else if $a == 1\nib = A\npost $b = 0\nrun = CommandListPaint\nelse\npost ib = null\nendif\ndrawindexed = 3, 0, 0\n",
            "else\nib = A\nendif\ndrawindexed = 3, 0, 0\n",
            "ib = A\nelse\nib = B\n",
            "if $a == 1\nib = A\nelse\nib = B\nelse\nib = C\nendif\nelse\ndrawindexed = 3, 0, 0\nendif\n",
            // no endif, one of two, and with an else
            "if $a == 1\nib = A\ndrawindexed = 3, 0, 0\n",
            "if $a == 1\nif $b == 1\nib = A\nendif\ndrawindexed = 3, 0, 0\npost ib = null\n",
            "if $a == 1\nib = A\nelse\nib = B\ndrawindexed = 3, 0, 0\n",
            // an endif too many, also beside another slip
            "if $a == 1\nib = A\nendif\nendif\ndrawindexed = 3, 0, 0\n",
            "ib = A\nendif\nelse if $a == 1\nib = B\nendif\nendif\ndrawindexed = 3, 0, 0\n",
            // words the loader doesn't take for these
            "if $a == 1\nib = A\nelseif $a == 2\nib = B\nendif\ndrawindexed = 3, 0, 0\n",
            "if $a == 1\nib = A\nendif ; the body\ndrawindexed = 3, 0, 0\n",
            "if($a == 1)\nib = A\nelse\nib = B\nendif\ndrawindexed = 3, 0, 0\n",
            "if $a == 1\nib = A\nelse if\nib = B\nend if\ndrawindexed = 3, 0, 0\n",
            // a size the loader reads wherever it stands in the section stays there
            "uav_byte_stride = 4\nib = A\nelse if $a == 1\nib = B\nendif\n",
        ] {
            let text = sec(body) + "\n[CommandListPaint]\nps-t0 = P\npost ps-t0 = null\n";
            holds(&text, None, &none);
            holds(&text.replace('\n', "\r\n"), None, &none);
        }
        // as before: only an endif too many is a comment, and the section keeps its lines
        assert!(!holds(&sec("ib = A\nendif\ndrawindexed = 3, 0, 0\n"), None, &none).contains(LIST));
        assert!(!holds(&sec("if $a == 1\nib = A\nelse if $a == 2\nib = B\nelse\nib = C\nendif\n"), None, &none).contains(LIST));
        // the loader takes a header that lost its bracket: the list isn't part of the section
        assert!(!holds("[TextureOverrideBody]\nhash = 11\nrun = CommandListPaint\n\n[CommandListPaint\nif $a == 1\nib = A\nendif\n", None, &none).contains(LIST));
        // the file ends inside the section
        holds("[TextureOverrideBody]\nhash = 11\nib = A\nelse\ndrawindexed = 3, 0, 0", None, &none);
    }

    #[test]
    fn a_condition_the_loader_cant_read_doesnt_open_the_gate() {
        let loader: HashSet<String> = ["$costume_mods".to_string()].into();
        let body = "if $swap == 1\nib = A\nelse\nib = B\nendif\ndrawindexed = 3, 0, 0\n";
        let text = |constants: &str| format!("[Constants]\n{constants}\n\n{}", sec(body));
        let all = |texts: &[&str]| known(texts.iter().copied(), &loader);
        let lists = |t: &str, k: &Known| {
            let own = if t.contains("local $swap") { ["$swap".to_string()].into() } else { HashSet::new() };
            holds(t, Some(k), &|c| refuses(c, Some(k), std::slice::from_ref(&own))).contains(LIST)
        };
        let (yes, no) = (text("global persist $Swap = 0"), text("global $other = 0"));
        assert!(!lists(&yes, &all(&[&yes])[0]));
        assert!(lists(&no, &all(&[&no])[0]));
        // a value with words behind it declares nothing
        let half = text("global $swap = 0 ; the hat");
        assert!(lists(&half, &all(&[&half])[0]));
        // another file declares it: only when both have one namespace
        let space = |t: &str| format!("namespace = Mine\\Hat\n{t}");
        assert!(lists(&no, &all(&[&no, &yes])[0]));
        let (a, b) = (space(&no), space(&yes).replace("Mine\\Hat", "mine/hat"));
        assert!(!lists(&a, &all(&[&a, &b])[0]));
        // the loader's own, one of the section's own, and another mod's, which nobody here can know
        for c in ["$costume_mods == 1", "$\\Other\\swap == 1", "DRAW_TYPE == 1 && !$swap", "abs($swap - 2) < 0.5", "ps-t0 == 3 || vb0->stride == 40", "$swap*2 + -1 >= (1 + 0x1)"] {
            let t = yes.replace("$swap == 1", c);
            assert!(!lists(&t, &all(&[&t])[0]), "{c}");
        }
        let local = no.replace("if $swap", "local $swap = 1\nif $swap");
        assert!(!lists(&local, &all(&[&local])[0]));
        // one made in a branch is gone behind it
        assert!(lists(&local.replace("local $swap = 1", "if DRAW_TYPE == 1\nlocal $swap = 1\nendif"), &all(&[&local])[0]));
        // half a condition
        for c in ["$swap = 1", "= $swap == 1", "$swap == 1 ; hat", "$swap == 0 ||", "($swap == 1", "$swap == 1)", "$swap 1", "&& $swap", "$swap == 1,2"] {
            let t = yes.replace("$swap == 1", c);
            assert!(lists(&t, &all(&[&t])[0]), "{c}");
        }
    }

    #[test]
    fn what_reads_a_gated_file_sees_the_authors_sections() {
        let open = "[TextureOverrideBody]\nhash = 11\nvb0 = ResourceP\nif $a == 1\nib = A\n\n[TextureOverrideHair]\nhash = 22\nib = H\n";
        for text in [BODY, open] {
            let w = holds(text, None, &none);
            let secs = |t: &str| crate::ini::parse(t).sections.iter().map(|s| (s.name.clone(), s.lines.len())).collect::<Vec<_>>();
            let (a, b) = (secs(text), secs(&w));
            assert_eq!(a.iter().map(|s| &s.0).collect::<Vec<_>>(), b.iter().map(|s| &s.0).collect::<Vec<_>>());
            // the gate's own lines on top: who is on screen, its if and its endif, and a priority where nothing matches
            for (a, b) in a.iter().zip(&b).skip(1) { assert!((a.1 + 3..=a.1 + 4).contains(&b.1), "{a:?} {b:?}"); }
            let heads: Vec<&str> = w.lines().filter_map(crate::keys::header_name).collect();
            assert_eq!(heads, a[1..].iter().map(|s| s.0.as_str()).collect::<Vec<_>>());
        }
    }

    #[test]
    fn a_present_in_two_pieces_is_one_section_to_the_loader() {
        // each piece whole: gated as ever. One with a slip, twice: a list each
        let two = |a: &str, b: &str| format!("[Present]\n{a}\n[TextureOverrideBody]\nhash = 11\nib = A\n\n[Present]\n{b}");
        assert!(!holds(&two("post $x = 0\n", "if $x\nrun = CommandListHelp\nendif\n"), None, &none).contains(LIST));
        let slip = "else if $x\n$y = 1\nendif\n";
        let w = holds(&two(slip, slip), None, &none);
        let lists: Vec<&str> = w.lines().filter(|l| l.starts_with(&format!("[{LIST}"))).collect();
        assert!(lists.len() == 2 && lists[0] != lists[1], "{w}");
        // an if of the first piece that the second one's endif may end: nobody can say what it guards
        let e = wrap(&two("if $x\n$y = 1\n", "$z = 1\nendif\n"), 1, 1).unwrap_err();
        assert_eq!(e, "the [Present] section has an if without an endif");
    }
}
