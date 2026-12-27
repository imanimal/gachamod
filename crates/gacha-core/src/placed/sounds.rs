//! Sound mods for the games with Wwise sound packages (`.pck`: Zenless Zone Zero, Star Rail). A mod is a few changed sounds, and
//! authors ship them in three ways: the whole package of one game version with the sounds in it, the sounds in folders named
//! after their place, or a `.zzar` file. A whole package from an older version would mute every sound that came since. So only the
//! sounds that differ from the game's own go into the library, and the package in the game's folder is made from the one the game
//! has now with the sounds of every mod that is on. The game reads a package in `Persistent` before its own in `StreamingAssets`.
//!
//! Read off the real packages of Zenless Zone Zero 3.4 (2026-12-25) and mods for it.
use crate::error::{Error, Result};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// A sound or a bank of sounds in a package.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Entry { id: u64, align: u32, len: u64, at: u64, lang: u32 }

/// A package's list: its banks, its streams, and its streams with long ids.
#[derive(Debug)]
pub(crate) struct Pck { path: PathBuf, langs: Vec<u8>, tables: [Vec<Entry>; 3] }

fn u32s(b: &[u8]) -> Vec<u32> { b.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect() }

impl Pck {
    pub fn read(path: &Path) -> Option<Pck> {
        let mut f = File::open(path).ok()?;
        let size = f.metadata().ok()?.len();
        let mut top = [0u8; 28];
        f.read_exact(&mut top).ok()?;
        if &top[..4] != b"AKPK" { return None; }
        let n: Vec<u64> = u32s(&top[4..]).into_iter().map(u64::from).collect();
        let (head, parts) = (n[0], &n[2..6]);
        if n[1] != 1 || head != 20 + parts.iter().sum::<u64>() || head + 8 > size || head > 64 << 20 { return None; }
        let mut part = |len: u64| { let mut b = vec![0u8; len as usize]; f.read_exact(&mut b).ok().map(|()| b) };
        let langs = part(parts[0])?;
        let mut tables: [Vec<Entry>; 3] = Default::default();
        for (i, t) in tables.iter_mut().enumerate() {
            let b = part(parts[i + 1])?;
            let v = u32s(&b);
            let (long, each) = (i == 2, if i == 2 { 6 } else { 5 });
            let count = *v.first()? as usize;
            if v.len() != 1 + count * each { return None; }
            for e in v[1..].chunks_exact(each) {
                let (id, r) = if long { (u64::from(e[0]) | u64::from(e[1]) << 32, &e[2..]) } else { (u64::from(e[0]), &e[1..]) };
                let e = Entry { id, align: r[0].max(1), len: r[1].into(), at: u64::from(r[2]) * u64::from(r[0].max(1)), lang: r[3] };
                if e.at + e.len > size { return None; }
                t.push(e);
            }
        }
        Some(Pck { path: path.into(), langs, tables })
    }
    fn bytes(&self, f: &mut File, e: &Entry) -> std::io::Result<Vec<u8>> {
        let mut b = vec![0u8; e.len as usize];
        f.seek(SeekFrom::Start(e.at))?;
        f.read_exact(&mut b).map(|()| b)
    }
}

/// The parts of a bank: (name, from, to) of each, and the sounds in it by id, place and length.
struct Bank { parts: Vec<([u8; 4], usize, usize)>, sounds: Vec<(u32, usize, usize)> }
impl Bank {
    fn read(b: &[u8]) -> Option<Bank> {
        let (mut at, mut parts) = (0, Vec::new());
        while at + 8 <= b.len() {
            let len = u32::from_le_bytes(b[at + 4..at + 8].try_into().ok()?) as usize;
            let to = at.checked_add(8 + len).filter(|t| *t <= b.len())?;
            parts.push((b[at..at + 4].try_into().ok()?, at + 8, to));
            at = to;
        }
        let part = |n: &[u8; 4]| parts.iter().find(|p| &p.0 == n).map(|p| (p.1, p.2));
        let ((from, to), data) = (part(b"DIDX")?, part(b"DATA")?);
        let sounds = u32s(&b[from..to]).chunks_exact(3).map(|e| (e[0], data.0 + e[1] as usize, e[2] as usize)).collect::<Vec<_>>();
        if sounds.iter().any(|s| s.1 + s.2 > data.1) { return None; }
        Some(Bank { parts, sounds })
    }
    /// The bank with other sounds in it, each as far from a round place as the one it replaces.
    fn with(&self, b: &[u8], new: &HashMap<u32, Vec<u8>>) -> Vec<u8> {
        let start = self.parts.iter().find(|p| &p.0 == b"DATA").map_or(0, |p| p.1);
        let mut order: Vec<&(u32, usize, usize)> = self.sounds.iter().collect();
        order.sort_by_key(|s| s.1);
        let (mut data, mut places) = (Vec::with_capacity(b.len()), HashMap::new());
        for (id, at, len) in order {
            while (start + data.len()) % 16 != at % 16 { data.push(0); }
            let sound = new.get(id).map_or(&b[*at..at + len], |v| v);
            places.insert(*id, (data.len() as u32, sound.len() as u32));
            data.extend_from_slice(sound);
        }
        let mut out = Vec::with_capacity(b.len());
        for (name, from, to) in &self.parts {
            let body = match name {
                b"DIDX" => self.sounds.iter().flat_map(|s| { let p = places[&s.0]; [s.0, p.0, p.1] }).flat_map(u32::to_le_bytes).collect(),
                b"DATA" => std::mem::take(&mut data),
                _ => b[*from..*to].to_vec(),
            };
            out.extend_from_slice(name);
            out.extend_from_slice(&(body.len() as u32).to_le_bytes());
            out.extend(body);
        }
        out
    }
}

/// Where a changed sound goes: in a bank of the package, or by itself.
type Spot = (Option<u64>, u64);

/// The sounds in `theirs` that differ from the game's own package, and of how many that both have.
fn changed(theirs: &Pck, own: &Pck) -> Result<(Vec<(Spot, Vec<u8>)>, usize)> {
    let (mut a, mut b) = (File::open(&theirs.path)?, File::open(&own.path)?);
    let (mut out, mut both) = (Vec::new(), 0);
    for (i, table) in theirs.tables.iter().enumerate() {
        let here: HashMap<(u64, u32), &Entry> = own.tables[i].iter().map(|e| ((e.id, e.lang), e)).collect();
        for t in table {
            let Some(o) = here.get(&(t.id, t.lang)) else { continue };
            let (t_bytes, o_bytes) = (theirs.bytes(&mut a, t)?, own.bytes(&mut b, o)?);
            if i > 0 {
                both += 1;
                if t_bytes != o_bytes { out.push(((None, t.id), t_bytes)); }
                continue;
            }
            let (Some(tb), Some(ob)) = (Bank::read(&t_bytes), Bank::read(&o_bytes)) else { continue };
            let mine: HashMap<u32, &[u8]> = ob.sounds.iter().map(|s| (s.0, &o_bytes[s.1..s.1 + s.2])).collect();
            for (id, at, len) in &tb.sounds {
                let Some(m) = mine.get(id) else { continue };
                both += 1;
                let new = &t_bytes[*at..at + len];
                if new != *m { out.push(((Some(t.id), u64::from(*id)), new.to_vec())); }
            }
        }
    }
    Ok((out, both))
}

/// Write the game's package `own` with other sounds in it to `out`. How many went in: the game may not have one anymore.
pub(crate) fn build(own: &Pck, sounds: &HashMap<Spot, PathBuf>, out: &Path) -> Result<usize> {
    let mut f = File::open(&own.path)?;
    let mut in_banks: HashMap<u64, HashMap<u32, Vec<u8>>> = HashMap::new();
    let mut alone: HashMap<u64, PathBuf> = HashMap::new();
    for ((bank, id), p) in sounds {
        match bank { Some(b) => { in_banks.entry(*b).or_default().insert(*id as u32, std::fs::read(p)?); } None => { alone.insert(*id, p.clone()); } }
    }
    let mut n = 0;
    // what each entry is now: its new bytes, or None for the game's own
    let mut new: Vec<Vec<Option<Vec<u8>>>> = Vec::new();
    for (i, table) in own.tables.iter().enumerate() {
        let mut v = Vec::with_capacity(table.len());
        for e in table {
            v.push(if i == 0 {
                match in_banks.get(&e.id) {
                    Some(add) => {
                        let b = own.bytes(&mut f, e)?;
                        match Bank::read(&b) {
                            Some(bank) => {
                                let mut fit: HashMap<u32, Vec<u8>> = HashMap::new();
                                for (id, at, len) in &bank.sounds { if let Some(s) = add.get(id).filter(|s| alike(s, &b[*at..at + len])) { fit.insert(*id, s.clone()); } }
                                n += fit.len();
                                (!fit.is_empty()).then(|| bank.with(&b, &fit))
                            }
                            None => None,
                        }
                    }
                    None => None,
                }
            } else {
                match alone.get(&e.id) {
                    Some(p) => { let s = std::fs::read(p)?; let mut head = Entry { len: e.len.min(4), ..e.clone() }; head.align = 1; let ok = alike(&s, &own.bytes(&mut f, &head)?); n += usize::from(ok); ok.then_some(s) }
                    None => None,
                }
            });
        }
        new.push(v);
    }
    let sizes = [own.langs.len(), 4 + own.tables[0].len() * 20, 4 + own.tables[1].len() * 20, 4 + own.tables[2].len() * 24];
    let head = 20 + sizes.iter().sum::<usize>();
    let mut w = BufWriter::with_capacity(1 << 20, File::create(out)?);
    w.write_all(b"AKPK")?;
    for v in [head, 1].into_iter().chain(sizes) { w.write_all(&(v as u32).to_le_bytes())?; }
    w.write_all(&own.langs)?;
    let round = |at: u64, to: u32| at.next_multiple_of(u64::from(to));
    let (mut at, mut places) = ((head + 8) as u64, Vec::new());
    for (i, table) in own.tables.iter().enumerate() {
        w.write_all(&(table.len() as u32).to_le_bytes())?;
        for (e, v) in table.iter().zip(&new[i]) {
            let len = v.as_ref().map_or(e.len, |v| v.len() as u64);
            at = round(at, e.align.max(16));
            places.push(at);
            if i == 2 { w.write_all(&e.id.to_le_bytes())?; } else { w.write_all(&(e.id as u32).to_le_bytes())?; }
            let block = u32::try_from(at / u64::from(e.align)).map_err(|_| Error::Invalid("The game's sound package would get too big".into()))?;
            for v in [e.align, len as u32, block, e.lang] { w.write_all(&v.to_le_bytes())?; }
            at += len;
        }
    }
    let mut pos = (head + 8) as u64;
    let mut from = BufReader::with_capacity(1 << 20, f);
    let mut places = places.into_iter();
    for (e, v) in own.tables.iter().flatten().zip(new.iter().flatten()) {
        let to = places.next().unwrap_or(pos);
        std::io::copy(&mut std::io::repeat(0).take(to - pos), &mut w)?;
        pos = to + match v {
            Some(v) => { w.write_all(v)?; v.len() as u64 }
            None => {
                from.seek(SeekFrom::Start(e.at))?;
                if std::io::copy(&mut (&mut from).take(e.len), &mut w)? != e.len { return Err(std::io::Error::from(std::io::ErrorKind::UnexpectedEof).into()); }
                e.len
            }
        };
    }
    w.into_inner().map_err(|e| Error::Io(e.into_error()))?.sync_all()?;
    Ok(n)
}
/// Both begin like the same kind of sound, so a text called .wem never gets into the game.
fn alike(new: &[u8], own: &[u8]) -> bool { new.len() > 4 && own.len() >= 4 && new[..4] == own[..4] }

// ── the game's packages ──

/// The game's sound packages by lowercase name: the file, and its path from `StreamingAssets`.
pub(crate) fn packages(game_dir: &Path) -> HashMap<String, (PathBuf, String)> {
    let mut out = HashMap::new();
    let Some(assets) = assets(game_dir) else { return out };
    for e in walkdir::WalkDir::new(&assets).max_depth(7).into_iter().flatten().filter(|e| e.file_type().is_file()) {
        let name = e.file_name().to_string_lossy().to_lowercase();
        if !name.ends_with(".pck") { continue; }
        let Ok(rel) = e.path().strip_prefix(&assets) else { continue };
        let rel = rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
        out.insert(name, (e.path().to_path_buf(), rel));
    }
    out
}
/// `StarRail_Data/StreamingAssets`.
pub(crate) fn assets(game_dir: &Path) -> Option<PathBuf> {
    std::fs::read_dir(game_dir).ok()?.flatten().filter(|e| e.file_name().to_string_lossy().ends_with("_Data")).map(|e| e.path().join("StreamingAssets")).find(|d| d.is_dir())
}

// ── a download ──

/// What came out of a download: how many sounds, how many that the game doesn't have, and packages from a version so different that
/// nobody can say what the mod changed.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Gathered { pub sounds: usize, pub gone: usize, pub unclear: Vec<String> }

const UNSURE_FROM: usize = 20;

/// Whether `f` is one of the files sound mods come as.
pub(crate) fn is_sound(name: &str) -> bool { [".pck", ".wem", ".zzar"].iter().any(|e| name.to_ascii_lowercase().ends_with(e)) }

/// The places of the sounds in a `.zzar` file, as text.
pub(crate) fn zzar_sounds(f: &Path) -> Vec<String> {
    zzar_list(f).map(|a| listed(&a).into_iter().map(|(p, (b, id), _)| format!("{}/{}/{id}", p.to_lowercase(), b.unwrap_or(0))).collect()).unwrap_or_default()
}
fn zzar_list(f: &Path) -> Option<serde_json::Value> {
    let mut z = zip::ZipArchive::new(BufReader::new(File::open(f).ok()?)).ok()?;
    let mut b = Vec::new();
    z.by_name("metadata.json").ok()?.take(64 << 20).read_to_end(&mut b).ok()?;
    serde_json::from_slice(&b).ok()
}

/// Put the sounds that the download in `from` changes into `to`, as `<package>/<bank or "direct">/<id>.wem`. `skip`: files that belong to
/// another version of the mod than the player picked.
pub(crate) fn gather(game_dir: &Path, from: &Path, skip: &dyn Fn(&Path) -> bool, to: &Path) -> Result<Gathered> {
    let packages = packages(game_dir);
    let files: Vec<PathBuf> = walkdir::WalkDir::new(from).sort_by_file_name().into_iter().flatten().filter(|e| e.file_type().is_file() && !skip(e.path())).map(|e| e.into_path()).collect();
    let name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut out = Gathered::default();
    let put = |rel: &str, (bank, id): Spot, b: &[u8]| -> Result<()> {
        let dir = to.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR)).join(bank.map_or("direct".into(), |b| b.to_string()));
        std::fs::create_dir_all(&dir)?;
        std::fs::write(dir.join(format!("{id}.wem")), b)?;
        Ok(())
    };
    // the sounds by themselves say exactly what changes, so a whole package that came with them isn't needed
    for f in files.iter().filter(|f| name(f).to_lowercase().ends_with(".wem")) {
        let Some((pck, spot)) = spot_of(from, f, &packages) else { continue };
        put(&packages[&pck].1, spot, &std::fs::read(f)?)?;
        out.sounds += 1;
    }
    for f in files.iter().filter(|f| name(f).to_lowercase().ends_with(".zzar")) {
        let Some(about) = zzar_list(f) else { continue };
        let mut z = zip::ZipArchive::new(BufReader::new(File::open(f)?)).map_err(|e| Error::Archive(e.to_string()))?;
        let mut read = |n: &str| -> Option<Vec<u8>> { let f = z.by_name(n).ok()?; if f.size() > 256 << 20 { return None; } let mut b = Vec::new(); f.take(256 << 20).read_to_end(&mut b).ok()?; Some(b) };
        for (pck, spot, file) in listed(&about) {
            let Some((_, rel)) = packages.get(&pck.to_lowercase()) else { out.gone += 1; continue };
            let Some(b) = read(&file) else { continue };
            put(rel, spot, &b)?;
            out.sounds += 1;
        }
    }
    // a .zzar file that was dropped on gachamod by itself is unpacked like any archive
    for f in files.iter().filter(|f| name(f) == "metadata.json") {
        let Some(about) = std::fs::read(f).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) else { continue };
        for (pck, spot, file) in listed(&about) {
            let Some((_, rel)) = packages.get(&pck.to_lowercase()) else { out.gone += 1; continue };
            let Some(at) = crate::archive::safe_relative(&file).and_then(|r| Some(f.parent()?.join(r))).filter(|p| p.is_file()) else { continue };
            put(rel, spot, &std::fs::read(at)?)?;
            out.sounds += 1;
        }
    }
    if out.sounds > 0 { return Ok(out); }
    for f in files.iter().filter(|f| name(f).to_lowercase().ends_with(".pck")) {
        let Some(((own, rel), theirs)) = packages.get(&name(f).to_lowercase()).zip(Pck::read(f)) else { out.gone += 1; continue };
        let Some(own) = Pck::read(own) else { continue };
        let (new, both) = changed(&theirs, &own)?;
        if both >= UNSURE_FROM && new.len() * 2 > both { out.unclear.push(name(f)); continue; }
        for (spot, b) in &new { put(rel, *spot, b)?; }
        out.sounds += new.len();
    }
    Ok(out)
}

/// The place a loose sound is for, by the folders it lies in: `SoundBank_SFX_1/428903628_bnk/134133939.wem`.
fn spot_of(from: &Path, f: &Path, packages: &HashMap<String, (PathBuf, String)>) -> Option<(String, Spot)> {
    let id: u64 = f.file_stem()?.to_str()?.parse().ok()?;
    let above: Vec<String> = f.strip_prefix(from).ok()?.parent()?.components().rev().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect();
    let pck = above.iter().map(|d| if d.ends_with(".pck") { d.clone() } else { format!("{d}.pck") }).find(|d| packages.contains_key(d))?;
    let bank = above.first().and_then(|d| d.trim_end_matches("_bnk").trim_end_matches(".bnk").parse().ok());
    Some((pck, (bank, id)))
}

/// The sounds in a `.zzar` file's list: by package ("SoundBank_SFX_1.pck", since version 3.0 "En/SoundBank_En_0.pck"), then by bank
/// or "direct", or in version 1.0 with the bank in each.
fn listed(about: &serde_json::Value) -> Vec<(String, Spot, String)> {
    let mut out = Vec::new();
    for (pck, inside) in about["replacements"].as_object().into_iter().flatten() {
        let pck = pck.rsplit(['/', '\\']).next().unwrap_or(pck);
        let mut one = |bank: Option<u64>, id: &str, v: &serde_json::Value| {
            let id = v["file_id"].as_str().unwrap_or(id);
            if let (Ok(id), Some(f)) = (id.rsplit('|').next().unwrap_or(id).parse(), v["wem_file"].as_str()) { out.push((pck.to_string(), (bank, id), f.to_string())); }
        };
        for (key, v) in inside.as_object().into_iter().flatten() {
            if v.get("wem_file").is_some() { one(v["bnk_id"].as_u64().or_else(|| v["bnk_id"].as_str()?.parse().ok()), key, v); }
            else { for (id, v) in v.as_object().into_iter().flatten() { one(key.trim_end_matches(".bnk").parse().ok(), id, v); } }
        }
    }
    out
}

/// The sounds of one mod in the library, by package (path from `StreamingAssets`).
pub(crate) fn of_mod(sounds: &Path) -> HashMap<String, HashMap<Spot, PathBuf>> {
    let mut out: HashMap<String, HashMap<Spot, PathBuf>> = HashMap::new();
    for e in walkdir::WalkDir::new(sounds).into_iter().flatten().filter(|e| e.file_type().is_file()) {
        let Ok(rel) = e.path().strip_prefix(sounds) else { continue };
        let parts: Vec<String> = rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
        let [pck @ .., bank, file] = parts.as_slice() else { continue };
        let Some(id) = file.strip_suffix(".wem").and_then(|i| i.parse().ok()) else { continue };
        if pck.is_empty() || (bank != "direct" && bank.parse::<u64>().is_err()) { continue; }
        out.entry(pck.join("/")).or_default().insert((bank.parse().ok(), id), e.into_path());
    }
    out
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// Every sound in a package, in the order of its lists, as the game would find it.
    pub fn all(path: &Path) -> Vec<(u32, Vec<u8>)> {
        let p = Pck::read(path).unwrap();
        let mut f = File::open(path).unwrap();
        let mut out = Vec::new();
        for (i, t) in p.tables.iter().enumerate() {
            for e in t {
                assert_eq!(e.at % 16, 0);
                let b = p.bytes(&mut f, e).unwrap();
                if i > 0 { out.push((e.id as u32, b)); continue; }
                let bank = Bank::read(&b).unwrap();
                assert_eq!(bank.parts.iter().map(|p| &p.0).collect::<Vec<_>>(), [b"BKHD", b"DIDX", b"DATA", b"HIRC"]);
                for (id, at, len) in &bank.sounds { assert_eq!((at - bank.parts[2].1) % 16, 0); out.push((*id, b[*at..at + len].to_vec())); }
            }
        }
        out
    }

    /// A real package of the game, written again without a change, says the same: GACHAMOD_REAL_GAME is the game's folder.
    #[test]
    #[ignore]
    fn a_real_package_stays_what_it_is() {
        let game = PathBuf::from(std::env::var_os("GACHAMOD_REAL_GAME").expect("the folder"));
        let d = tempfile::tempdir().unwrap();
        let mut n = 0;
        for (own, rel) in packages(&game).into_values() {
            let p = Pck::read(&own).unwrap_or_else(|| panic!("{rel} can't be read"));
            n += 1;
            if !["SoundBank_SFX_1.pck", "SoundBank_En_0.pck", "10110.pck"].iter().any(|w| rel.ends_with(w)) { continue; }
            let out = d.path().join("x.pck");
            // one sound as it is, so that its bank is written anew
            let mut f = File::open(&own).unwrap();
            let first = p.tables[0].iter().find_map(|e| { let b = p.bytes(&mut f, e).ok()?; let bank = Bank::read(&b)?; let s = *bank.sounds.first()?; Some((e.id, s.0, b[s.1..s.1 + s.2].to_vec())) });
            let mut with = HashMap::new();
            if let Some((bank, id, b)) = first { let at = d.path().join("s.wem"); std::fs::write(&at, b).unwrap(); with.insert((Some(bank), u64::from(id)), at); }
            assert_eq!(build(&p, &with, &out).unwrap(), with.len());
            let (a, b) = (std::fs::read(&own).unwrap(), std::fs::read(&out).unwrap());
            let new = Pck::read(&out).unwrap();
            let (mut fa, mut fb) = (File::open(&own).unwrap(), File::open(&out).unwrap());
            for (x, y) in p.tables.iter().flatten().zip(new.tables.iter().flatten()) { assert_eq!((x.id, x.lang, x.align), (y.id, y.lang, y.align)); assert!(p.bytes(&mut fa, x).unwrap() == new.bytes(&mut fb, y).unwrap(), "{rel} {}", x.id); }
            println!("{rel}: {} and {} bytes, the same: {}", a.len(), b.len(), a == b);
        }
        println!("{n} packages read");
    }
}
