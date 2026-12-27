//! Made-up `.pak` mods for the games that load those (paks.rs), lying where players and other mod managers put them, for
//! migrate/readers.rs to find. Owner: MODTOOLS area.

use super::managers::{Ctx, write_json};
use super::FakeMod;
use crate::error::Result;
use crate::paks::{empty_pak, AURORA, NONE, SET_HEADER};
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};

/// How many of the catalog's mods a library of these has.
const FEW: usize = 6;

impl Ctx {
    /// The game's project folder, with its Content.
    fn project(&self) -> PathBuf { super::project_dir(&super::game_dir(&self.root, self.game), self.game) }
    /// A mod's set in `dir`, its `.pak` with this ending behind it. The path in it says whose skin it is.
    fn set_at(&mut self, dir: &Path, m: &FakeMod, end: &str) -> Result<()> {
        fs::create_dir_all(dir)?;
        let stem = format!("{}_99_P", m.name.replace(' ', ""));
        let what = if self.game.id == "sp" { format!("SilverPalace/Content/ArtRes/CharRes/Hero/{}/Default/Role/Textures/T_{}.uasset", m.character, m.hash) }
            else { format!("HT/Content/Characters/Player/025_{}/Textures/T_{}.uasset", m.character.to_lowercase(), m.hash) };
        fs::write(dir.join(format!("{stem}.pak{end}")), empty_pak())?;
        fs::write(dir.join(format!("{stem}.utoc")), utoc(&[&what]))?;
        fs::write(dir.join(format!("{stem}.ucas")), what)?;
        self.made += 1;
        Ok(())
    }
    fn few(&mut self) -> Vec<FakeMod> { self.list.truncate(FEW); self.list.clone() }
}

/// Put into the game's folder by hand, so all of them are on. Silver Palace's lie there by themselves, for the other game
/// all but the first are in folders of their own.
pub(super) fn by_hand(c: &mut Ctx) -> Result<()> {
    let mods = c.mods.clone();
    for (i, m) in c.few().iter().enumerate() {
        c.list[i].on = true;
        let dir = if i == 0 || c.game.id == "sp" { mods.clone() } else { mods.join(&m.name) };
        c.set_at(&dir, m, "")?;
    }
    if c.game.id == "sp" { fs::write(crate::paks::plugin_dir(&c.project()).join("SpLocalContent.uplugin"), "{}")?; }
    Ok(())
}

/// Aurora Launcher: a folder per character in `Content\Paks\AuroraMods`, what is off with ".disabled" behind its .pak.
pub(super) fn aurora(c: &mut Ctx) -> Result<()> {
    let home = c.project().join("Content").join("Paks").join(AURORA);
    for m in &c.few() { c.set_at(&home.join(m.character).join(&m.name), m, if m.on { "" } else { ".disabled" })?; }
    c.files.push(home);
    Ok(())
}

/// Silverium: a library with a folder per mod, and a copy in the game of each that is on.
pub(super) fn silverium(c: &mut Ctx) -> Result<()> {
    let (lib, live) = (super::home(&c.root).join("Documents").join("Silverium mods"), c.project().join("Binaries").join("Win64").join("SilveriumMods"));
    for m in &c.few() {
        c.set_at(&lib.join(&m.name), m, "")?;
        if let Some(id) = m.gb { write_json(&lib.join(&m.name).join(".silverium-gb.json"), &json!({ "gbModId": id, "gbVersion": "1.0" }))?; }
        if m.on { crate::migrate::copy_tree(&lib.join(&m.name), &live.join(&m.name))?; }
    }
    let config = super::roaming(&c.root).join("Silverium").join("config.json");
    write_json(&config, &json!({ "managedLibraryPath": lib.to_string_lossy() }))?;
    c.files.extend([config, lib]);
    Ok(())
}

// ── a set's table of contents ──

fn text(s: &str) -> Vec<u8> { [&(s.len() as u32 + 1).to_le_bytes()[..], s.as_bytes(), &[0]].concat() }

/// The id of a file's chunk: a made-up one of the package, then what kind of chunk it is.
fn chunk_id(f: &str) -> [u8; 12] {
    let mut id = [0u8; 12];
    for (i, c) in f.bytes().enumerate() { id[i % 8] = id[i % 8].wrapping_mul(31).wrapping_add(c); }
    id[11] = 1;
    id
}

/// A `.utoc` as retoc writes it (version 7, nothing compressed), every file in a folder of its own chain. It says nothing of its `.ucas`.
pub(crate) fn utoc(files: &[&str]) -> Vec<u8> { table(files, &[]) }

/// A whole set, `.utoc` and `.ucas`: files, each with the ones it brings along (a model its materials, from this set or the game).
pub(crate) fn set(files: &[(&str, &[&str])]) -> (Vec<u8>, Vec<u8>) {
    let (mut entries, mut lists) = (Vec::<u8>::new(), Vec::<u8>::new());
    for (i, (_, brings)) in files.iter().enumerate() {
        entries.extend((brings.len() as u32).to_le_bytes());
        entries.extend((((files.len() - i) * 16 + lists.len()) as u32).to_le_bytes());
        entries.extend([0; 8]);
        for b in *brings { lists.extend(&chunk_id(b)[..8]); }
    }
    entries.extend(lists);
    let mut header = [&0x496F_436E_u32.to_le_bytes()[..], &4u32.to_le_bytes(), &[7; 8], &(files.len() as u32).to_le_bytes()].concat();
    for (f, _) in files { header.extend(&chunk_id(f)[..8]); }
    header.extend((entries.len() as u32).to_le_bytes());
    header.extend(entries);
    let (mut data, mut pieces) = (Vec::<u8>::new(), Vec::new());
    for part in files.iter().map(|(f, _)| f.as_bytes()).chain([&header[..]]) { pieces.push((data.len(), part.len())); data.extend(part); }
    (table(&files.iter().map(|(f, _)| *f).collect::<Vec<_>>(), &pieces), data)
}

/// `pieces`: where each file's data is in the `.ucas`, and the set's own list of its files last.
fn table(files: &[&str], pieces: &[(usize, usize)]) -> Vec<u8> {
    let (mut names, mut dirs, mut entries) = (Vec::<String>::new(), vec![[NONE, NONE, NONE, NONE]], Vec::<[u32; 3]>::new());
    for (i, f) in files.iter().enumerate() {
        let (folder, file) = f.rsplit_once('/').unwrap_or(("", f));
        names.push(folder.into());
        names.push(file.into());
        entries.push([names.len() as u32 - 1, NONE, i as u32]);
        let next = dirs[0][1];
        dirs.push([names.len() as u32 - 2, NONE, next, entries.len() as u32 - 1]);
        dirs[0][1] = dirs.len() as u32 - 1;
    }
    let mut dir = text("../../../");
    dir.extend((dirs.len() as u32).to_le_bytes());
    for d in &dirs { for x in d { dir.extend(x.to_le_bytes()); } }
    dir.extend((entries.len() as u32).to_le_bytes());
    for e in &entries { for x in e { dir.extend(x.to_le_bytes()); } }
    dir.extend((names.len() as u32).to_le_bytes());
    for n in &names { dir.extend(text(n)); }

    let chunks = files.len() as u32 + 1;
    let mut b = b"-==--==--==--==-".to_vec();
    b.extend([7, 0, 0, 0]);
    for x in [144, chunks, pieces.len() as u32, 12, 0, 32, 65536, dir.len() as u32, 1] { b.extend(x.to_le_bytes()); }
    b.resize(80, 0);
    b.push(8);
    b.resize(144, 0);
    for f in files { b.extend(chunk_id(f)); }
    b.extend([7, 7, 7, 7, 7, 7, 7, 7, 0, 0, 0, SET_HEADER]);
    if pieces.is_empty() { b.extend(vec![0; chunks as usize * 10]); }
    for (i, (_, len)) in pieces.iter().enumerate() { b.extend(&(i as u64 * 65536).to_be_bytes()[3..]); b.extend(&(*len as u64).to_be_bytes()[3..]); }
    for (at, len) in pieces { b.extend(&(*at as u64).to_le_bytes()[..5]); for _ in 0..2 { b.extend(&(*len as u32).to_le_bytes()[..3]); } b.push(0); }
    b.extend(dir);
    b
}
