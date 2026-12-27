//! Which of several mods can be on at the same time: a character wears one skin, and a game with `.pak` mods crashes on two
//! sets that change the same file.
use super::*;

/// The mods given, each with the one that counts for it: itself, or for a sub-mod its parent (an add-on is never another skin).
struct Read { rows: Vec<ModEntry>, facts: Vec<QuickFacts>, ignored: HashSet<String> }

impl Read {
    fn of(db: &Db, game: &str, rows: Vec<ModEntry>) -> Read {
        let dirs: Vec<&Path> = rows.iter().map(|m| Path::new(&m.path)).collect();
        Read { facts: ini::quick_facts_all(&dirs), ignored: ini::ignored_pairs(db, game), rows }
    }
    fn clash(&self, a: usize, b: usize) -> bool {
        let (m, o) = (&self.rows[a], &self.rows[b]);
        let same = m.character.as_deref().is_some_and(|c| o.character.as_deref().is_some_and(|d| c.eq_ignore_ascii_case(d)));
        self.crash(a, b) || same && may_clash(m, o, &self.ignored) && same_thing((m, &self.facts[a]), (o, &self.facts[b]))
    }
    /// Two sets of `.pak` files with one file in common, also ones that are nobody's skin.
    fn crash(&self, a: usize, b: usize) -> bool {
        let (f, g) = (&self.facts[a], &self.facts[b]);
        f.paks && g.paks && may_clash(&self.rows[a], &self.rows[b], &self.ignored) && f.active.iter().any(|h| g.active.binary_search(h).is_ok())
    }
}

/// Goes through `ids` in order and leaves out each mod that can't be on together with one before it: the ids that are left,
/// and the ones left out, each with the mod it clashes with.
pub fn together(db: &Db, game: &str, ids: &[String]) -> Result<(Vec<String>, Vec<(String, String)>)> { by(db, game, ids, Read::clash) }

/// `together` where the only thing that counts is that the game crashes on the two.
pub(super) fn without_crash(db: &Db, game: &str, ids: &[String]) -> Result<(Vec<String>, Vec<(String, String)>)> { by(db, game, ids, Read::crash) }

fn by(db: &Db, game: &str, ids: &[String], apart: fn(&Read, usize, usize) -> bool) -> Result<(Vec<String>, Vec<(String, String)>)> {
    let all: HashMap<String, ModEntry> = list(db, game)?.into_iter().map(|m| (m.id.clone(), m)).collect();
    let asked: Vec<(&String, &ModEntry)> = ids.iter().filter_map(|i| { let m = all.get(i)?; Some((i, m.parent.as_ref().and_then(|p| all.get(p)).unwrap_or(m))) }).collect();
    let read = Read::of(db, game, asked.iter().map(|(_, m)| (*m).clone()).collect());
    let (mut on, mut out): (Vec<usize>, Vec<(String, String)>) = (Vec::new(), Vec::new());
    for (n, (id, _)) in asked.iter().enumerate() {
        match on.iter().find(|o| apart(&read, n, **o)) {
            Some(o) => out.push(((*id).clone(), asked[*o].0.clone())),
            None => on.push(n),
        }
    }
    Ok((on.into_iter().map(|n| asked[n].0.clone()).collect(), out))
}

/// For each of `ids` that is off while another skin of its character is on: that one, the newest when there are several.
pub fn off_for(db: &Db, game: &str, ids: &[String]) -> Result<HashMap<String, String>> {
    let all = list(db, game)?;
    let who = |m: &ModEntry| m.character.as_deref().map(str::to_lowercase);
    let off: Vec<&ModEntry> = all.iter().filter(|m| !m.enabled && m.parent.is_none() && m.character.is_some() && ids.contains(&m.id)).collect();
    let mut on: Vec<&ModEntry> = all.iter().filter(|o| o.enabled && o.parent.is_none() && off.iter().any(|m| who(m) == who(o))).collect();
    on.sort_by_key(|m| std::cmp::Reverse(m.installed_at));
    let near: Vec<&ModEntry> = off.into_iter().filter(|m| on.iter().any(|o| who(m) == who(o))).collect();
    let n = near.len();
    let read = Read::of(db, game, near.into_iter().chain(on).cloned().collect());
    Ok((0..n).filter_map(|m| {
        let o = (n..read.rows.len()).find(|o| read.clash(m, *o))?;
        Some((read.rows[m].id.clone(), read.rows[o].id.clone()))
    }).collect())
}
