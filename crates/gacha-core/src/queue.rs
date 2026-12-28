//! The download queue's data: items, their states and the snapshot the UI shows. The runner that downloads and
//! installs lives in src-tauri/src/runner.rs. Owner: ONLINE area (docs/spec.md, "Downloads").
//!
//! Items live in memory (`Queue`) and are saved to `queue_items` on every state change (not on progress), so the
//! queue survives a restart: `load` turns a download or install that was cut off back into Waiting, and the runner
//! resumes it from the .part file or the kept archive.

use crate::db::Db;
use crate::error::{Error, Result};
use crate::install::{Candidate, InstallMeta};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::time::Instant;

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS queue_items (id INTEGER PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS downloads (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    game TEXT NOT NULL,
    gb_mod_id INTEGER,
    file_id INTEGER,
    path TEXT NOT NULL,
    size INTEGER NOT NULL,
    md5 TEXT NOT NULL,
    downloaded_at INTEGER NOT NULL
);
";
pub fn migrate(_db: &Db) -> Result<()> { Ok(()) }

/// What the UI sends to queue a GameBanana file, a file on another site by its link (`url` with no `file_id`, direct.rs), or a file or
/// folder from disk (`local_path`, no download step).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct QueueRequest {
    pub game: String,
    pub gb_mod_id: u64,
    pub file_id: u64,
    pub url: String,
    pub file_name: String,
    pub size: u64,
    pub md5: Option<String>,
    pub meta: InstallMeta,
    /// A thumbnail URL for the queue row.
    pub thumb: Option<String>,
    /// An archive or folder on this PC to install instead of downloading. Folders are copied, never moved.
    pub local_path: Option<String>,
    /// Other files of the same mod, best first, tried in turn when this one has no mod in it (a Blender file the
    /// newest-first pick chose). Only set when gachamod picked the file itself, never for a file the user picked.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub alternates: Vec<AltFile>,
    /// Files of the same mod that go over this one once it is in, in this order (a new .ini for the game's last update).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub then: Vec<AltFile>,
    /// For a file the user picked: the mod's main one, installed first when this one turns out to go over it and the mod isn't here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub main: Option<AltFile>,
    /// The player put this file in the place of the one the mod in `meta.replaces` has. Else it is an update of it.
    pub swap: bool,
}

/// Another file of the same GameBanana mod (`QueueRequest::alternates`).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct AltFile {
    pub file_id: u64,
    pub url: String,
    pub file_name: String,
    pub size: u64,
    pub md5: Option<String>,
    /// When the file was added on GameBanana (unix seconds).
    pub added: Option<i64>,
    /// What it is called once it is in, for one that goes over the mod and can also stand beside it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum ItemState {
    Waiting,
    Downloading { received: u64, total: Option<u64> },
    Installing,
    /// The archive held several mods; the UI asks (event variants-needed) and answers with queue_choose.
    /// `looks`: they are looks of the same files, so taking all of them is no answer. `home`: they are the mods the files can
    /// go into, the likeliest first, and a mod of its own.
    NeedsChoice { candidates: Vec<Candidate>, #[serde(default)] looks: bool, #[serde(default)] home: bool },
    // rename_all above renames variants only, so fields inside a variant need their own name.
    Done { #[serde(rename = "modIds", alias = "mod_ids")] mod_ids: Vec<String> },
    Failed { message: String },
    Cancelled,
}

impl ItemState {
    pub fn finished(&self) -> bool { matches!(self, ItemState::Done { .. } | ItemState::Failed { .. } | ItemState::Cancelled) }
    pub fn active(&self) -> bool { matches!(self, ItemState::Downloading { .. } | ItemState::Installing) }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct QueueItem {
    pub id: u64,
    pub req: QueueRequest,
    #[serde(flatten)]
    pub state: ItemState,
    pub added_at: i64,
    pub finished_at: Option<i64>,
    /// The downloaded archive, once it is complete (kept until the install succeeds).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archive: Option<String>,
    /// The unpacked files while the UI picks variants.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub staging: Option<String>,
    /// Candidate keys the user picked (NeedsChoice answered).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choose: Vec<String>,
    /// Nothing in it was a mod for the game's loader, so nothing went in Mods: what it is (install.rs, `elsewhere`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elsewhere: Option<String>,
    /// No new mod went in: its files went into one that is here, or are in Mods already. What was said about that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// The mod in `mod_ids` has the same files, so nothing went in.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub here: bool,
    /// What gachamod can do with those files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<crate::install::NextStep>,
    /// What the install is doing while it runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<crate::install::InstallProgress>,
    /// Files passed over because they had no mod in them, by name ("enhanced_xingqiu_blend.7z").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skipped: Vec<String>,
    /// It waits for this site, which doesn't answer (`Queue::down`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offline: Option<String>,
    /// The player stopped it for now, with this much of it here. It counts as Waiting, and nothing starts it but Resume.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paused: Option<PausedAt>,
    /// Its finished file vanished once already (an antivirus), so it isn't downloaded again by itself.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub vanished: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PausedAt { pub received: u64, pub total: Option<u64> }

/// A site that doesn't answer. Its downloads wait, and one quiet question finds out when it's back (runner.rs).
#[derive(Debug)]
pub struct Down { pub ask_at: Instant, pub asking: bool, pub url: String }

impl QueueItem {
    /// Where it is downloaded from.
    pub fn link(&self) -> String {
        if self.req.file_id > 0 { format!("https://gamebanana.com/dl/{}", self.req.file_id) } else { self.req.url.clone() }
    }
    /// The GameBanana pages this one's files can go into a mod of: its own and the ones it needs.
    pub fn pages(&self) -> impl Iterator<Item = u64> + '_ { std::iter::once(self.req.gb_mod_id).chain(self.req.meta.needs.iter().map(|n| n.id)).filter(|p| *p > 0) }
    /// It waits and has to be downloaded first.
    pub fn to_download(&self) -> bool { self.state == ItemState::Waiting && self.staging.is_none() && !self.ready_to_install() }
    /// The request for the first file that goes over this one, once this one is in as `placed`.
    pub fn follow_up(&self, placed: &[String]) -> Option<QueueRequest> {
        let (f, rest) = self.req.then.split_first()?;
        let mut req = QueueRequest {
            file_id: f.file_id, url: f.url.clone(), file_name: f.file_name.clone(), size: f.size, md5: f.md5.clone(),
            alternates: Vec::new(), then: rest.to_vec(), main: None, ..self.req.clone()
        };
        req.meta.replaces = None;
        req.meta.setups.clear();
        if f.name.is_some() { req.meta.name = f.name.clone(); }
        req.meta.goes_with = match placed { [one] => Some(one.clone()), _ => None };
        if let Some(s) = req.meta.source.as_mut() {
            s.file_id = Some(f.file_id);
            s.file_name = Some(f.file_name.clone());
            s.remote_updated = f.added.or(s.remote_updated);
        }
        Some(req)
    }
    /// Ready to install: the archive is here, or it is a local file or folder.
    pub fn ready_to_install(&self) -> bool {
        self.req.local_path.is_some() || self.archive.as_deref().is_some_and(|a| std::path::Path::new(a).is_file())
    }
    /// Move on to the next alternate file after the current one turned out to hold no mod: the request now points at
    /// it and the item waits to download it. `later`: the current file goes over the mod's own ones, so it is installed
    /// after them. False when there is no other file to try.
    pub fn try_next_file(&mut self, later: bool) -> bool {
        if self.req.alternates.is_empty() { return false; }
        let next = self.req.alternates.remove(0);
        let name = std::mem::take(&mut self.req.file_name);
        if later {
            let added = self.req.meta.source.as_ref().and_then(|s| s.remote_updated);
            self.req.then.insert(0, AltFile { file_id: self.req.file_id, url: std::mem::take(&mut self.req.url), file_name: name, size: self.req.size, md5: self.req.md5.take(), added, name: None });
        } else { self.skipped.push(name); }
        self.req.file_id = next.file_id;
        self.req.url = next.url;
        self.req.file_name = next.file_name;
        self.req.size = next.size;
        self.req.md5 = next.md5;
        if let Some(src) = self.req.meta.source.as_mut() {
            src.file_id = Some(next.file_id);
            src.file_name = Some(self.req.file_name.clone());
            if next.added.is_some() { src.remote_updated = next.added; }
        }
        self.archive = None;
        self.staging = None;
        self.choose.clear();
        self.progress = None;
        self.state = ItemState::Waiting;
        true
    }

    /// It waits for a mod that is here now: one from the page it is for, or from its own.
    pub fn waited_for(&self, pages: &[u64]) -> bool {
        let next = match &self.next { Some(crate::install::NextStep::GetMod { id, .. }) => Some(*id), _ => None };
        matches!(self.state, ItemState::Done { .. }) && self.elsewhere.is_some() && self.ready_to_install()
            && next.or((self.req.gb_mod_id > 0 && self.next.is_none() && self.req.meta.others).then_some(self.req.gb_mod_id)).is_some_and(|p| pages.contains(&p))
    }
    /// Try it again.
    pub fn again(&mut self) {
        self.state = ItemState::Waiting;
        self.finished_at = None;
        self.elsewhere = None;
        self.note = None;
        self.here = false;
        self.next = None;
        self.paused = None;
    }

    /// The name shown in toasts.
    pub fn name(&self) -> String {
        self.req.meta.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| {
            if self.req.file_name.is_empty() { "the mod".into() } else { self.req.file_name.clone() }
        })
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct QueueSummary { pub running: u32, pub waiting: u32, pub paused: u32, pub needs_choice: u32, pub done: u32, pub failed: u32 }

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueSnapshot { pub items: Vec<QueueItem>, pub summary: QueueSummary }

/// How far one running item is, sent many times a second instead of the whole snapshot: bytes for a download, the
/// current step for an install. The UI patches that one row; state changes still come as a full snapshot.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct QueueProgress {
    pub id: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub received: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<crate::install::InstallProgress>,
}

/// The queue in memory (saved to `queue_items` so it survives a restart).
#[derive(Debug, Default)]
pub struct Queue {
    pub items: Vec<QueueItem>,
    pub next_id: u64,
    /// The sites that don't answer now, by name (`download::site_of`).
    pub down: HashMap<String, Down>,
}

/// Finished installs kept in the list across restarts.
pub const KEEP_DONE: usize = 300;

impl Queue {
    /// Progress of every item that is downloading or installing.
    pub fn progress(&self) -> Vec<QueueProgress> {
        self.items.iter().filter_map(|i| match &i.state {
            ItemState::Downloading { received, total } => Some(QueueProgress { id: i.id, received: Some(*received), total: *total, progress: None }),
            ItemState::Installing => i.progress.clone().map(|p| QueueProgress { id: i.id, received: None, total: None, progress: Some(p) }),
            _ => None,
        }).collect()
    }

    pub fn snapshot(&self) -> QueueSnapshot {
        let mut s = QueueSummary::default();
        for i in &self.items {
            match i.state {
                ItemState::Downloading { .. } | ItemState::Installing => s.running += 1,
                ItemState::Waiting if i.paused.is_some() => s.paused += 1,
                ItemState::Waiting => s.waiting += 1,
                ItemState::NeedsChoice { .. } => s.needs_choice += 1,
                ItemState::Done { .. } => s.done += 1,
                ItemState::Failed { .. } => s.failed += 1,
                ItemState::Cancelled => {}
            }
        }
        QueueSnapshot { items: self.items.clone(), summary: s }
    }

    /// The saved queue. Work that a restart cut off goes back to Waiting: a download resumes from its .part file, an
    /// install runs again from the kept archive (or downloads again when it is gone). A choice whose unpacked
    /// files were cleaned up unpacks again.
    pub fn load(db: &Db) -> Result<Queue> {
        let mut st = db.conn.prepare("SELECT id, data FROM queue_items ORDER BY id")?;
        let rows: Vec<(i64, String)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?;
        let mut q = Queue::default();
        for (id, data) in rows {
            let Ok(mut item) = serde_json::from_str::<QueueItem>(&data) else {
                let _ = db.conn.execute("DELETE FROM queue_items WHERE id = ?1", [id]);
                continue;
            };
            match &item.state {
                ItemState::Downloading { .. } | ItemState::Installing => item.state = ItemState::Waiting,
                ItemState::NeedsChoice { .. } if !item.staging.as_deref().is_some_and(|s| std::path::Path::new(s).is_dir()) => {
                    item.staging = None;
                    // ask again once it is unpacked again
                    if item.choose.is_empty() { item.state = ItemState::Waiting; }
                }
                _ => {}
            }
            item.offline = None;
            q.next_id = q.next_id.max(item.id + 1);
            q.items.push(item);
        }
        if q.next_id == 0 { q.next_id = 1; }
        for id in q.prune_done() { let _ = delete_item(db, id); }
        Ok(q)
    }

    /// Forget the oldest finished installs past `KEEP_DONE`, so the list (sent whole to the window on every change)
    /// doesn't grow forever. Failed and cancelled rows stay for Retry. Returns the ids dropped.
    pub fn prune_done(&mut self) -> Vec<u64> {
        let mut done: Vec<(i64, u64)> = self.items.iter().filter(|i| matches!(i.state, ItemState::Done { .. })).map(|i| (i.finished_at.unwrap_or(0), i.id)).collect();
        if done.len() <= KEEP_DONE { return Vec::new(); }
        done.sort_unstable();
        let gone: HashSet<u64> = done[..done.len() - KEEP_DONE].iter().map(|d| d.1).collect();
        self.items.retain(|i| !gone.contains(&i.id));
        gone.into_iter().collect()
    }

    /// A site answers again: what waited for it goes on.
    pub fn came_back(&mut self, site: &str) {
        self.down.remove(site);
        for i in self.items.iter_mut().filter(|i| i.offline.as_deref() == Some(site)) { i.offline = None; }
    }

    /// Ask the sites that don't answer again now: the player pressed something.
    pub fn ask_now(&mut self) { for d in self.down.values_mut() { d.ask_at = Instant::now(); } }

    /// Add a request as a Waiting item. The same GameBanana file already waiting or running is not added twice; a paused one
    /// goes on.
    pub fn add(&mut self, req: QueueRequest) -> QueueItem {
        if (req.file_id > 0 || !req.url.is_empty()) && req.local_path.is_none() {
            // a file on another site goes by its link
            let same = |i: &QueueItem| i.req.file_id == req.file_id && (req.file_id > 0 || i.req.url == req.url);
            if let Some(i) = self.items.iter_mut().find(|i| i.req.game == req.game && same(i) && !i.state.finished()) {
                i.paused = None;
                // one the player clicked in Browse, and now a .gmod file says how it is set up
                // (or the same file opened again: what was picked last counts)
                if i.state != ItemState::Installing {
                    let have = &mut i.req.meta.setups;
                    for s in req.meta.setups {
                        match have.iter().position(|h| h.sidecar.id == s.sidecar.id) { Some(k) => have[k] = s, None => have.push(s) }
                    }
                }
                return i.clone();
            }
        }
        if self.next_id == 0 { self.next_id = 1; }
        let item = QueueItem {
            id: self.next_id, req, state: ItemState::Waiting, added_at: crate::db::now(), finished_at: None,
            archive: None, staging: None, choose: Vec::new(), progress: None, elsewhere: None, note: None, here: false, next: None, skipped: Vec::new(),
            offline: None, paused: None, vanished: false,
        };
        self.next_id += 1;
        self.items.push(item.clone());
        item
    }

    pub fn get(&self, id: u64) -> Option<&QueueItem> { self.items.iter().find(|i| i.id == id) }
    pub fn get_mut(&mut self, id: u64) -> Option<&mut QueueItem> { self.items.iter_mut().find(|i| i.id == id) }

    pub fn require(&mut self, id: u64) -> Result<&mut QueueItem> {
        self.get_mut(id).ok_or_else(|| Error::Invalid("That download isn't in the list anymore".into()))
    }

    /// Set a state, stamping the finish time for final states. Returns the item for saving.
    pub fn set_state(&mut self, id: u64, state: ItemState) -> Option<QueueItem> {
        let item = self.get_mut(id)?;
        item.finished_at = state.finished().then(crate::db::now);
        item.state = state;
        Some(item.clone())
    }

    pub fn remove(&mut self, id: u64) -> Option<QueueItem> {
        let i = self.items.iter().position(|i| i.id == id)?;
        Some(self.items.remove(i))
    }

    /// Drop finished items (done, failed, cancelled). Returns them.
    pub fn clear_finished(&mut self) -> Vec<QueueItem> {
        let (gone, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut self.items).into_iter().partition(|i| i.state.finished());
        self.items = keep;
        gone
    }
}

/// Save one item (after a state change).
pub fn save_item(db: &Db, item: &QueueItem) -> Result<()> {
    db.conn.execute(
        "INSERT INTO queue_items (id, data) VALUES (?1, ?2) ON CONFLICT(id) DO UPDATE SET data = excluded.data",
        params![item.id as i64, serde_json::to_string(item)?],
    )?;
    Ok(())
}

/// Save several items in one transaction (a batch Retry).
pub fn save_items(db: &Db, items: &[QueueItem]) -> Result<()> {
    if items.is_empty() { return Ok(()); }
    let tx = db.conn.unchecked_transaction()?;
    for item in items { save_item(db, item)?; }
    tx.commit()?;
    Ok(())
}

pub fn delete_item(db: &Db, id: u64) -> Result<()> {
    db.conn.execute("DELETE FROM queue_items WHERE id = ?1", [id as i64])?;
    Ok(())
}

/// Delete several items in one transaction (Clear finished, or rows pruned past `KEEP_DONE`).
pub fn delete_items(db: &Db, ids: &[u64]) -> Result<()> {
    if ids.is_empty() { return Ok(()); }
    let tx = db.conn.unchecked_transaction()?;
    for &id in ids { delete_item(db, id)?; }
    tx.commit()?;
    Ok(())
}

/// Note a finished download (kept for the record and for reusing an archive that is still on disk).
pub fn record_download(db: &Db, item: &QueueItem, path: &str, size: u64, md5: &str) -> Result<()> {
    db.conn.execute(
        "INSERT INTO downloads (game, gb_mod_id, file_id, path, size, md5, downloaded_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![item.req.game, item.req.gb_mod_id as i64, item.req.file_id as i64, path, size as i64, md5, crate::db::now()],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn done_state_uses_the_ui_field_name() {
        let s = serde_json::to_value(ItemState::Done { mod_ids: vec!["a".into()] }).unwrap();
        assert_eq!(s, serde_json::json!({ "state": "done", "modIds": ["a"] }));
        let old: ItemState = serde_json::from_str(r#"{"state":"done","mod_ids":["b"]}"#).unwrap();
        assert_eq!(old, ItemState::Done { mod_ids: vec!["b".into()] });
    }

    fn req(file_id: u64) -> QueueRequest {
        QueueRequest {
            game: "zzz".into(), gb_mod_id: 5, file_id, url: format!("https://gamebanana.com/dl/{file_id}"), file_name: "a.zip".into(), size: 10,
            md5: Some("abc".into()), meta: InstallMeta { name: Some("Coca Cola".into()), ..Default::default() }, ..Default::default()
        }
    }

    #[test]
    fn rows_round_trip_and_resume() {
        let db = Db::memory().unwrap();
        let mut q = Queue::default();
        let a = q.add(req(1));
        let b = q.add(req(2));
        let c = q.add(req(3));
        assert_eq!(q.add(req(1)).id, a.id, "the same file is not queued twice");
        let mut other = Queue::default();
        let elsewhere = |url: &str| QueueRequest { url: url.into(), ..req(0) };
        let ids: Vec<u64> = ["https://github.com/a/b/x.zip", "https://github.com/a/c/x.zip", "https://github.com/a/b/x.zip"].map(|u| other.add(elsewhere(u)).id).to_vec();
        assert_eq!((ids[0] != ids[1], ids[0] == ids[2]), (true, true), "files of other sites go by their link");
        q.set_state(a.id, ItemState::Downloading { received: 3, total: Some(10) });
        q.set_state(b.id, ItemState::NeedsChoice { candidates: vec![Candidate { key: "x".into(), label: "X".into(), ..Default::default() }], looks: false, home: false });
        q.get_mut(b.id).unwrap().staging = Some("Z:/nowhere/staging".into());
        q.set_state(c.id, ItemState::Failed { message: "no".into() });
        for i in &q.items { save_item(&db, i).unwrap(); }

        let json = serde_json::to_value(&q.items[0]).unwrap();
        assert_eq!(json["state"], "downloading");
        assert_eq!(json["received"], 3);
        assert_eq!(json["req"]["fileId"], 1);

        let back = Queue::load(&db).unwrap();
        assert_eq!(back.items.len(), 3);
        assert_eq!(back.items[0].state, ItemState::Waiting);
        assert_eq!(back.items[1].state, ItemState::Waiting, "a choice whose files are gone unpacks again");
        assert!(back.items[2].finished_at.is_some());
        assert_eq!(back.items[2].req, q.items[2].req);
        assert_eq!(back.next_id, 4);

        let mut back = back;
        assert_eq!(back.clear_finished().len(), 1);
        delete_item(&db, c.id).unwrap();
        assert_eq!(Queue::load(&db).unwrap().items.len(), 2);
        assert_eq!(back.snapshot().summary.waiting, 2);
    }

    #[test]
    fn a_paused_download_stays_paused_until_it_is_wanted() {
        let db = Db::memory().unwrap();
        let mut q = Queue::default();
        let id = q.add(req(1)).id;
        let i = q.get_mut(id).unwrap();
        i.paused = Some(PausedAt { received: 3, total: Some(10) });
        i.offline = Some("GameBanana".into());
        save_items(&db, &q.items).unwrap();
        let mut back = Queue::load(&db).unwrap();
        assert_eq!((back.items[0].paused, back.items[0].offline.as_deref()), (Some(PausedAt { received: 3, total: Some(10) }), None));
        assert_eq!((back.snapshot().summary.waiting, back.snapshot().summary.paused), (0, 1));
        assert_eq!(serde_json::to_value(&back.items[0]).unwrap()["paused"], serde_json::json!({ "received": 3, "total": 10 }));
        // Install on the same file again
        assert_eq!((back.add(req(1)).id, back.items[0].paused), (id, None));
    }

    #[test]
    fn a_new_ini_follows_the_main_file() {
        let mut q = Queue::default();
        let mut r = req(9);
        r.file_name = "patch_1-1_ini_files.zip".into();
        r.meta.source = Some(crate::model::ModSource { file_id: Some(9), file_name: Some(r.file_name.clone()), remote_updated: Some(900), ..Default::default() });
        r.alternates = vec![AltFile { file_id: 8, url: "u8".into(), file_name: "muscles.zip".into(), added: Some(500), ..Default::default() }];
        let id = q.add(r).id;
        let i = q.get_mut(id).unwrap();
        assert!(i.follow_up(&[]).is_none());
        assert!(i.try_next_file(true));
        assert!(i.skipped.is_empty(), "it isn't passed over, it comes later");
        assert_eq!((i.req.file_id, i.req.meta.source.as_ref().and_then(|s| s.remote_updated)), (8, Some(500)));
        let next = i.follow_up(&["m".into()]).unwrap();
        assert_eq!((next.file_id, next.file_name.as_str(), next.alternates.len(), next.then.len()), (9, "patch_1-1_ini_files.zip", 0, 0));
        assert_eq!((next.meta.goes_with.as_deref(), next.meta.name.as_deref()), (Some("m"), i.req.meta.name.as_deref()));
        assert_eq!(next.meta.source.unwrap().remote_updated, Some(900));
        // beside several it stands alone, and a name it brings is its own
        i.req.then[0].name = Some("Coat (fix)".into());
        let next = i.follow_up(&["a".into(), "b".into()]).unwrap();
        assert_eq!((next.meta.goes_with, next.meta.name.as_deref()), (None, Some("Coat (fix)")));
    }

    #[test]
    fn a_file_with_no_mod_moves_on_to_the_next() {
        let mut r = req(1);
        r.file_name = "xingqiu_blend.7z".into();
        r.meta.source = Some(crate::model::ModSource { site: "gamebanana".into(), mod_id: 5, file_id: Some(1), file_name: Some("xingqiu_blend.7z".into()), ..Default::default() });
        r.alternates = vec![AltFile { file_id: 2, url: "https://gamebanana.com/dl/2".into(), file_name: "outfit_v111.7z".into(), size: 20, md5: Some("def".into()), added: Some(99), name: None }];
        let mut q = Queue::default();
        let a = q.add(r);
        let i = q.get_mut(a.id).unwrap();
        i.archive = Some("Z:/downloads/1-xingqiu_blend.7z".into());
        i.state = ItemState::Installing;
        assert!(i.try_next_file(false));
        assert_eq!((i.req.file_id, i.req.file_name.as_str(), i.req.size), (2, "outfit_v111.7z", 20));
        assert_eq!(i.req.meta.source.as_ref().unwrap().file_id, Some(2));
        assert_eq!(i.req.meta.source.as_ref().unwrap().remote_updated, Some(99));
        assert_eq!(i.skipped, vec!["xingqiu_blend.7z".to_string()]);
        assert!(i.archive.is_none() && i.state == ItemState::Waiting);
        assert!(!i.try_next_file(false), "nothing left to try");

        let json = serde_json::to_value(&*i).unwrap();
        assert!(json["req"].get("alternates").is_none());
        assert_eq!(json["skipped"][0], "xingqiu_blend.7z");
    }

    #[test]
    fn old_finished_installs_are_forgotten() {
        let db = Db::memory().unwrap();
        let mut q = Queue::default();
        for n in 0..(KEEP_DONE as u64 + 5) {
            let i = q.add(QueueRequest { file_id: n + 100, ..req(0) });
            q.set_state(i.id, ItemState::Done { mod_ids: vec![] });
            q.get_mut(i.id).unwrap().finished_at = Some(n as i64);
        }
        let failed = q.add(req(9));
        q.set_state(failed.id, ItemState::Failed { message: "no".into() });
        q.get_mut(failed.id).unwrap().finished_at = Some(-1);
        for i in &q.items { save_item(&db, i).unwrap(); }
        let back = Queue::load(&db).unwrap();
        assert_eq!(back.items.len(), KEEP_DONE + 1);
        // the oldest went, and failed rows stay for Retry
        assert!(back.get(1).is_none() && back.get(failed.id).is_some());
        assert_eq!(Queue::load(&db).unwrap().items.len(), KEEP_DONE + 1);
    }

    #[test]
    fn batch_saves_and_deletes() {
        let db = Db::memory().unwrap();
        let mut q = Queue::default();
        let ids: Vec<u64> = (1..=4).map(|n| q.add(req(n)).id).collect();
        save_items(&db, &q.items).unwrap();
        save_items(&db, &[]).unwrap();
        assert_eq!(Queue::load(&db).unwrap().items.len(), 4);
        for &id in &ids[..2] { q.set_state(id, ItemState::Failed { message: "no".into() }); }
        save_items(&db, &q.items[..2]).unwrap();
        assert!(Queue::load(&db).unwrap().items[..2].iter().all(|i| matches!(i.state, ItemState::Failed { .. })));
        delete_items(&db, &[ids[0], ids[2], 999]).unwrap();
        delete_items(&db, &[]).unwrap();
        let back: Vec<u64> = Queue::load(&db).unwrap().items.iter().map(|i| i.id).collect();
        assert_eq!(back, vec![ids[1], ids[3]]);
    }
}
