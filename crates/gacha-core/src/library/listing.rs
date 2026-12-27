//! A folder read once. The scan asks a lot about every mod (its size, its inis, its parts, its picture), and each
//! question used to read the folder again and open files only for their size and time. The folder's own list has those
//! next to the names (on Windows they come with it), so one read answers all of it.

use super::*;
use std::time::SystemTime;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Kind { File, Dir, Link, Other }

#[derive(Debug)]
pub(crate) struct Seen {
    pub path: PathBuf,
    pub name: String,
    pub kind: Kind,
    /// A file's size and last write; 0 and 1970 for the rest.
    pub len: u64,
    pub time: SystemTime,
    /// Online only: OneDrive (or another such program) downloads the file when something reads it.
    pub away: bool,
    /// What a folder holds, once `deepen` has read it.
    pub inside: Listing,
}

/// FILE_ATTRIBUTE_OFFLINE, _RECALL_ON_OPEN or _RECALL_ON_DATA_ACCESS.
#[cfg(windows)]
fn online_only(m: &fs::Metadata) -> bool { std::os::windows::fs::MetadataExt::file_attributes(m) & 0x44_1000 != 0 }
#[cfg(not(windows))]
fn online_only(_: &fs::Metadata) -> bool { false }

/// A file that makes its folder a mod, or a part of one: an ini, live or turned off by name, or a set of a `.pak` mod.
pub(super) fn is_mod_file(name: &str) -> bool { is_ini(name) || is_off_ini(name) || crate::paks::makes_mod(name) }
/// A mod's folder for what goes beside the game's exe, with something in it (paks/code.rs).
fn holds_code(d: &Seen) -> bool { d.name.eq_ignore_ascii_case(crate::paks::code::WIN) && d.inside.all.iter().any(|s| s.kind == Kind::Dir || crate::paks::code::guard::is_code(&s.name)) }

#[derive(Debug, Default)]
pub(crate) struct Listing { pub all: Vec<Seen>, whole: bool }

impl Listing {
    /// The folder's own entries, in its own order.
    pub fn top(dir: &Path) -> std::io::Result<Listing> {
        let all = fs::read_dir(dir)?.flatten().filter_map(|e| {
            let ft = e.file_type().ok()?;
            let kind = if ft.is_symlink() { Kind::Link } else if ft.is_dir() { Kind::Dir } else if ft.is_file() { Kind::File } else { Kind::Other };
            let meta = if kind == Kind::File { e.metadata().ok() } else { None };
            Some(Seen {
                path: e.path(),
                name: e.file_name().to_string_lossy().into_owned(),
                kind,
                len: meta.as_ref().map_or(0, |m| m.len()),
                away: meta.as_ref().is_some_and(online_only),
                time: meta.and_then(|m| m.modified().ok()).unwrap_or(SystemTime::UNIX_EPOCH),
                inside: Listing::default(),
            })
        }).collect();
        Ok(Listing { all, whole: false })
    }

    /// The folder and everything below it, links left alone. Empty when it can't be read.
    pub fn whole(dir: &Path) -> Listing {
        let mut l = Listing::top(dir).unwrap_or_default();
        l.deepen();
        l
    }

    /// Read the folders below too, 16 deep.
    pub fn deepen(&mut self) {
        fn fill(l: &mut Listing, depth: u32) {
            l.whole = true;
            if depth > 16 { return; }
            for d in l.all.iter_mut().filter(|s| s.kind == Kind::Dir) {
                d.inside = Listing::top(&d.path).unwrap_or_default();
                fill(&mut d.inside, depth + 1);
            }
        }
        if !self.whole { fill(self, 1); }
    }

    /// The folder as the walk over Mods needs it: whole when it looks like a mod, else only its own entries.
    pub fn for_walk(dir: &Path) -> Listing {
        let mut l = Listing::top(dir).unwrap_or_default();
        if l.all.iter().any(|s| s.kind != Kind::Dir && (s.name == SIDECAR_FILE || is_ini(&s.name) || is_off_ini(&s.name) || crate::paks::makes_mod(&s.name))) { l.deepen(); }
        l
    }

    pub fn dirs(&self) -> impl Iterator<Item = &Seen> { self.all.iter().filter(|s| s.kind == Kind::Dir) }

    pub fn file_names(&self) -> Vec<String> { self.all.iter().filter(|s| s.kind == Kind::File).map(|s| s.name.clone()).collect() }

    /// Every file at most `deepest` folders down (1: the folder's own), in the order a walk meets them: its path from
    /// the top with forward slashes, how deep it is, and what the list says of it. `into` leaves entries out.
    pub fn files<'a>(&'a self, deepest: usize, into: &dyn Fn(&Seen) -> bool, f: &mut dyn FnMut(String, usize, &'a Seen)) {
        self.visit("", 1, deepest, into, f)
    }

    fn visit<'a>(&'a self, at: &str, depth: usize, deepest: usize, into: &dyn Fn(&Seen) -> bool, f: &mut dyn FnMut(String, usize, &'a Seen)) {
        if depth > deepest { return; }
        for s in &self.all {
            if !into(s) { continue; }
            let rel = if at.is_empty() { s.name.clone() } else { format!("{at}/{}", s.name) };
            match s.kind {
                Kind::Dir => s.inside.visit(&rel, depth + 1, deepest, into, f),
                Kind::File => f(rel, depth, s),
                Kind::Link | Kind::Other => {}
            }
        }
    }

    /// The file `rel` names from the top, spelled as the folder spells it.
    pub fn find(&self, rel: &Path) -> Option<&Seen> {
        let mut at = self;
        let mut parts = rel.components().map(|c| c.as_os_str().to_string_lossy()).peekable();
        while let Some(p) = parts.next() {
            let s = at.all.iter().find(|s| s.name == p)?;
            if parts.peek().is_none() { return (s.kind == Kind::File).then_some(s); }
            at = &s.inside;
        }
        None
    }

    /// Size, file count and ini count, without the shader copies gachamod compiles beside a mod's own. Links are not
    /// followed.
    pub fn facts(&self) -> Facts {
        // size and file count include turned-off variants inside the mod; the ini count doesn't (3DMigoto skips them)
        fn walk(l: &Listing, f: &mut Facts, root: bool, off: bool) {
            for s in &l.all {
                if s.kind == Kind::Dir { walk(&s.inside, f, false, off || is_disabled_name(&s.name)); }
                if s.kind != Kind::File || s.name.starts_with(SIDECAR_FILE) || s.name == PART_FILE || crate::shaders::is_compiled(&s.name) { continue; }
                f.files += 1;
                f.size += s.len;
                if !off && is_ini(&s.name) && !is_disabled_name(&s.name) { f.inis += 1; }
                if root { f.root_files.push(s.name.clone()); }
            }
        }
        let mut f = Facts::default();
        walk(self, &mut f, true, false);
        f
    }

    /// A mod folder that 3DMigoto skips although its name doesn't say so: every ini in it, at any depth, was turned
    /// off by renaming (another manager's way of turning a mod off).
    pub fn only_off_inis(&self) -> bool {
        fn walk(l: &Listing, off: &mut bool, depth: u32) -> bool {
            if depth > 8 { return true; }
            for s in &l.all {
                if s.kind == Kind::Dir {
                    // Hestia's box of a mod's files
                    if depth == 0 && s.name.eq_ignore_ascii_case(HESTIA_OFF) { *off = true; continue; }
                    if !is_disabled_name(&s.name) && !skip_dir(&s.name) && !walk(&s.inside, off, depth + 1) { return false; }
                } else if is_off_ini(&s.name) { *off = true; }
                else if is_ini(&s.name) || crate::paks::makes_mod(&s.name) { return false; }
            }
            true
        }
        let mut off = false;
        walk(self, &mut off, 0) && off
    }

    /// A mod's file is in the folder or below it.
    pub fn holds_mod(&self) -> bool {
        fn look(l: &Listing, depth: u32) -> bool {
            depth <= 8 && l.all.iter().any(|s| match s.kind {
                Kind::File => is_mod_file(&s.name),
                Kind::Dir => !skip_dir(&s.name) && (look(&s.inside, depth + 1) || holds_code(s)),
                Kind::Link | Kind::Other => false,
            })
        }
        look(self, 0)
    }

    /// The folders inside a mod that are parts of it (parts.rs): the ones with an ini (live or turned off by name) in
    /// them or below. With only one and no ini next to it, that folder is the whole mod, and the parts are the ones in
    /// it. None when there's nothing to choose between.
    pub fn part_folders(&self) -> Vec<&Seen> {
        // a version of a mod with programs is a folder with its `Win64` in it (paks/code.rs)
        let found: Vec<&Seen> = self.dirs().filter(|d| !skip_dir(&d.name) && !holds_code(d) && d.inside.holds_mod()).collect();
        let root_ini = self.all.iter().any(|s| s.kind == Kind::File && (is_ini(&s.name) || crate::paks::makes_mod(&s.name)) && !is_disabled_name(&s.name));
        match found.as_slice() {
            [only] if !root_ini => if is_disabled_name(&only.name) { Vec::new() } else { only.inside.part_folders() },
            _ => found,
        }
    }
}
