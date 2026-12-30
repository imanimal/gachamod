// Demo handlers for the ONLINE area's commands (lib/api/online.ts). Owner: ONLINE area.
// Downloads are faked with timers: progress over a few seconds, a short install, then a mod in demoDb.mods. About one
// install in four asks to pick among three variants, so the picker can be tried in a browser.
import { demoEmit, isMenuWindow, registerDemo } from "../tauri";
import { EVENTS, type ModEntry } from "../api/types";
import type { Candidate, DirectFiles, InstallOutcome, QueueItem, QueueRequest, QueueSnapshot } from "../api/online";
import { demoDb, demoId, demoNow, demoWait } from "./db";
import { demoReplaced, demoRestoreRemoved, demoSetParts } from "./library";
import { leftScene, offlineScene, placedScene, rowsScene } from "./scenario";
import { demoChanged } from "./system";

let items: QueueItem[] = [];
let nextId = 1;
const timers = new Map<number, number>();
const chosen = new Map<number, string[]>();

/** The sound package put there by hand came into the library. */
let taken = false;
// `?placed`: what a download that didn't go in says, with its button
const LINES: Array<[string, string, QueueItem["next"]]> = [
  ["Fluffy Ears", "These files go into Coca Cola Maid, a mod you don't have. Once that one is in, this follows by itself", { do: "getMod", id: 541187, name: "Coca Cola Maid" }],
  ["Fix All Mods", "This program repairs mods after a game update. gachamod doesn't run programs from downloads, but has fixes of that kind in Mods, Problems", { do: "problems" }],
  ["Icon Pack", "Only a text file inside. The mod itself is on mega.nz. Download it there, then drop the file on gachamod", { do: "open", url: "https://mega.nz/", name: "mega.nz" }],
  ["Night Theme", "This mod goes into the game's folder, and gachamod doesn't know where that is. Pick the folder, then this goes in", { do: "pickGame" }],
  ["Coat Source", "It only has files for editing the mod (like a .blend file), nothing the game loads. Install another file from the mod's download page", null],
];
if (placedScene) for (const [name, elsewhere, next] of LINES) items.push({
  id: nextId++, addedAt: demoNow(), finishedAt: demoNow(), state: "done", modIds: [], elsewhere, next, archive: "C:\\Users\\Player\\a.zip",
  req: { game: "zzz", gbModId: 0, fileId: 0, url: "", fileName: `${name}.zip`, size: 0, meta: { name } },
});

if (rowsScene) {
  const row = (name: string, state: Partial<QueueItem> & Record<string, unknown>) => items.push({
    id: nextId++, addedAt: demoNow(), finishedAt: null, archive: `C:\\Users\\Player\\${name}.zip`,
    req: { game: "zzz", gbModId: 541187, fileId: 1, url: "https://gamebanana.com/dl/1", fileName: `${name}.zip`, size: 90 * 1024 * 1024, meta: { name } }, ...state,
  } as unknown as QueueItem);
  row("Broken Coat", { state: "failed", message: "The downloaded archive is damaged or incomplete. Press Retry to download it again", finishedAt: demoNow() });
  row("Stopped Coat", { state: "cancelled", finishedAt: demoNow() });
  row("Resting Coat", { state: "waiting", archive: null, paused: { received: 3e7, total: 9e7 } });
  row("Far Coat", { state: "waiting", archive: null, offline: "GameBanana" });
  row("Coat in Parts", { state: "needsChoice", candidates: ["Red", "Blue"].map((label) => ({ key: label, label, iniCount: 1, size: 2e7, preview: null })) });
  row("Coat to Come", { state: "waiting", archive: null, paused: { received: 0, total: null } });
}
if (leftScene) for (const n of [1, 2, 3]) items.push({
  id: nextId++, addedAt: demoNow(), finishedAt: null, state: "waiting",
  req: { game: "zzz", gbModId: 0, fileId: 0, url: "https://gamebanana.com/dl/1", fileName: `outfit_${n}.zip`, size: (40 + n * 60) * 1024 * 1024, meta: { name: `Outfit ${n}` } },
});
let told = false;
/** `?offline`: no connection from a third of the first download on, until Retry. */
let gone = false, back = !offlineScene;
/** How much is here of a download that was stopped. */
const parts = new Map<number, number>();

const finished = (i: QueueItem) => i.state === "done" || i.state === "failed" || i.state === "cancelled";

function snapshot(): QueueSnapshot {
  const s = { running: 0, waiting: 0, needsChoice: 0, done: 0, failed: 0 };
  for (const i of items) {
    if (i.state === "downloading" || i.state === "installing") s.running++;
    else if (i.state === "waiting" && !i.paused) s.waiting++;
    else if (i.state === "needsChoice") s.needsChoice++;
    else if (i.state === "done") s.done++;
    else if (i.state === "failed") s.failed++;
  }
  return { items: items.map((i) => ({ ...i })), summary: s };
}

function emit() { demoEmit(EVENTS.queue, snapshot()); }

function set(id: number, patch: Partial<QueueItem> & { state: QueueItem["state"] } & Record<string, unknown>) {
  items = items.map((i) => (i.id === id ? ({ ...stripState(i), ...patch, finishedAt: ["done", "failed", "cancelled"].includes(patch.state) ? demoNow() : null } as QueueItem) : i));
}
function stripState(i: QueueItem) {
  const { id, req, addedAt, finishedAt, archive, staging, choose } = i;
  return { id, req, addedAt, finishedAt, archive, staging, choose };
}

function stop(id: number) {
  const t = timers.get(id);
  if (t !== undefined) { clearInterval(t); timers.delete(id); }
}

function pump() {
  const downloading = items.filter((i) => i.state === "downloading").length;
  let slots = 3 - downloading;
  const installing = items.some((i) => i.state === "installing");
  let startedInstall = installing;
  for (const i of items) {
    if (i.state !== "waiting" || i.paused) continue;
    if (i.archive || i.req.localPath || chosen.has(i.id)) {
      if (!startedInstall) { startedInstall = true; install(i.id); }
    } else if (gone) set(i.id, { state: "waiting", offline: "GameBanana" });
    else if (slots > 0) { slots--; download(i.id); }
  }
}

function download(id: number) {
  const item = items.find((i) => i.id === id);
  if (!item) return;
  const total = item.req.size > 0 ? item.req.size : 24 * 1024 * 1024;
  let received = parts.get(id) ?? 0;
  set(id, { state: "downloading", received, total });
  emit();
  const step = total / (12 + Math.floor(Math.random() * 10));
  timers.set(id, window.setInterval(() => {
    received = Math.min(total, received + step * (0.6 + Math.random() * 0.8));
    parts.set(id, Math.round(received));
    if (!back && !gone && received > total / 3) {
      gone = true;
      for (const i of items) if (i.state === "downloading") { stop(i.id); set(i.id, { state: "waiting", offline: "GameBanana" }); }
      pump();
      emit();
      return;
    }
    if (received >= total) {
      stop(id);
      parts.delete(id);
      set(id, { state: "waiting", archive: `%APPDATA%\\gachamod\\downloads\\${item.req.game}\\${item.req.fileId}-${item.req.fileName}` });
      emit();
      pump();
      return;
    }
    // like runner.rs: bytes go out as a small progress event, not a whole snapshot
    set(id, { state: "downloading", received: Math.round(received), total });
    demoEmit(EVENTS.queueProgress, [{ id, received: Math.round(received), total }]);
  }, 250));
}

function variants(item: QueueItem): Candidate[] {
  const base = item.req.meta.name ?? "Mod";
  // sets of .pak files: two groups of versions, and one that goes along with any of them
  if (item.req.game === "sp" || item.req.game === "nte") {
    return [["0 - Main/Coat", 0], ["0 - Main/Coat_NoMask", 0], ["1 - Sword/Sword_Big", 3], ["1 - Sword/Sword_Long", 3], ["1 - Sword/Sword_Small", 3], ["0 - Main/Size89"]].map(([k, group], n) => ({
      key: String(k), label: String(k).split("/")[1]!, iniCount: 0, size: (90 - n * 14) * 1024 * 1024, preview: null, ...(typeof group === "number" ? { group } : {}),
    }));
  }
  return ["Default", "No jacket", "Alt colour"].map((v, n) => ({
    key: `${base}/${v}`, label: v, iniCount: 1 + n, size: (18 + n * 7) * 1024 * 1024,
    preview: n === 0 ? item.req.meta.previewUrl ?? null : null,
  }));
}

function install(id: number) {
  const item = items.find((i) => i.id === id);
  if (!item) return;
  set(id, { state: "installing", progress: { step: `Unpacking ${item.req.fileName || "the archive"}`, done: 0, total: 0, mods: [], placed: 0 } });
  emit();
  timers.set(id, window.setTimeout(() => {
    timers.delete(id);
    const cur = items.find((i) => i.id === id);
    if (!cur || cur.state !== "installing") return;
    const g = demoDb.games.find((x) => x.id === cur.req.game);
    if (g && !g.modsDir) {
      const message = `${g.name} has no mod loader folder yet. Settings, Games installs the mod loader or finds the folder`;
      set(id, { state: "failed", message });
      emit();
      demoEmit(EVENTS.toast, { text: `Couldn't install ${cur.req.meta.name}: ${message}`, bad: true, failed: { game: g.id, item: id, file: null } });
      pump();
      return;
    }
    // a file from this PC once more, like install.rs `same_files`
    const same = cur.req.meta.source || cur.req.meta.again ? undefined : demoDb.mods.get(cur.req.game)?.find((m) => !m.source && m.name === cur.req.meta.name);
    if (same) {
      const note = `${same.name} is in Mods already, with the same files`;
      set(id, { state: "done", modIds: [same.id], note, here: true, archive: null, staging: null, progress: null });
      emit();
      demoEmit(EVENTS.toast, { text: note, bad: false, open: { game: cur.req.game, modId: same.id, page: null }, installed: [], here: id });
      pump();
      return;
    }
    let keys = chosen.get(id);
    if (!keys && Math.random() < 0.25) {
      const candidates = variants(cur);
      if (demoDb.settings.get("downloads.allParts") !== "0") keys = candidates.map((c) => c.key);
    }
    if (!keys && Math.random() < 0.25) {
      const candidates = variants(cur);
      set(id, { state: "needsChoice", candidates, staging: "%APPDATA%\\gachamod\\staging\\demo" });
      emit();
      demoEmit(EVENTS.variantsNeeded, { id, game: cur.req.game, name: cur.req.meta.name ?? cur.req.fileName, candidates });
      pump();
      return;
    }
    chosen.delete(id);
    const was = demoDb.mods.get(cur.req.game)?.find((x) => x.id === cur.req.meta.replaces), had = was?.source;
    const added = place(cur, keys ?? []);
    set(id, { state: "done", modIds: added.map((m) => m.id), archive: null, staging: null, progress: null });
    emit();
    demoEmit(EVENTS.libraryChanged, { game: cur.req.game });
    const m = added[0];
    const verb = cur.req.meta.replaces ? "Updated" : "Installed";
    const what = m?.name ?? "the mod";
    if (demoDb.settings.get(`${cur.req.game}.${cur.req.game === "nte" ? "anomaly" : "silverium"}`) !== "1") demoChanged(cur.req.game);
    const older = cur.req.swap || had?.modId === cur.req.meta.source?.modId && !!had && (cur.req.meta.source?.remoteUpdated ?? 0) <= (had.remoteUpdated ?? 0);
    const again = older && had?.fileId === cur.req.meta.source?.fileId;
    demoEmit(EVENTS.toast, { text: again ? `Downloaded ${what} again` : older ? `Now using ${cur.req.fileName}` : m?.character ? `${verb} ${what} for ${m.character}` : `${verb} ${what}`, bad: false, open: m ? { game: cur.req.game, modId: m.id, page: m.source?.modId } : null, installed: cur.req.meta.replaces ? [] : added.map((x) => x.id), menu: isMenuWindow(),
      replaced: older && !again && was ? { trash: demoReplaced(was), file: cur.req.fileName } : null });
    pump();
  }, 900));
}

function place(item: QueueItem, keys: string[]): ModEntry[] {
  const game = item.req.game;
  const list = demoDb.mods.get(game) ?? [];
  const meta = item.req.meta;
  const name = meta.name || item.req.fileName.replace(/\.(zip|7z|rar)$/i, "") || "New mod";
  const character = meta.character ?? null;
  const group = character ?? meta.category ?? "Other";
  // several picked folders install as one mod with parts (library.parts)
  const labels = keys.length === 1 ? keys.map((k) => k.split("/").pop() ?? k) : [null];
  const modsDir = demoDb.games.find((g) => g.id === game)?.modsDir ?? "C:\\Users\\Player\\Mods";
  const old = meta.replaces ? list.find((m) => m.id === meta.replaces) : undefined;
  const out: ModEntry[] = labels.map((label, n) => {
    const display = label ? `${name} - ${label}` : name;
    // new mods come in off (an update keeps the old copy's state below)
    const on = false;
    const folder = `${on ? "" : "DISABLED "}${display}`;
    const base: ModEntry = {
      id: demoId(), game, name: display, folder, relPath: `${group}/${folder}`,
      path: `${modsDir}\\${group}\\${folder}`, enabled: on, character, group,
      source: meta.source ?? null, version: meta.version ?? null, installedAt: demoNow(), sizeBytes: (12 + Math.floor(Math.random() * 60)) * 1024 * 1024,
      fileCount: 8 + Math.floor(Math.random() * 30), iniCount: 1, preview: meta.previewUrl ?? null, tags: [], notes: null, favorite: false,
      nsfw: !!meta.nsfw, hasKeys: Math.random() < 0.5, conflicts: 0, updateAvailable: false,
      parts: keys.length > 1 ? keys.length : 0,
    };
    if (keys.length > 1) demoSetParts(base.id, keys.map((k) => k.split("/").pop() ?? k));
    return n === 0 && old ? { ...old, source: base.source, version: base.version, installedAt: base.installedAt, sizeBytes: base.sizeBytes, fileCount: base.fileCount, preview: old.customPreview ? old.preview : base.preview, updateAvailable: false } : n === 0 ? demoRestoreRemoved(game, base) : base;
  });
  const rest = old ? list.filter((m) => m.id !== old.id) : list;
  demoDb.mods.set(game, [...out, ...rest]);
  return out;
}

/** What a link to another site leads to, without asking anyone (backend direct.rs): two archives for a site with releases, the file for a
 *  link to one, none for a site that needs a visit. */
function directFiles(link: string): DirectFiles {
  const u = new URL(link), host = u.hostname.replace(/^www\./, ""), path = u.pathname.split("/").filter(Boolean), last = decodeURIComponent(path[path.length - 1] ?? "");
  const site = ({ "github.com": "GitHub", "gitlab.com": "GitLab", "codeberg.org": "Codeberg", "huggingface.co": "Hugging Face", "dropbox.com": "Dropbox", "drive.google.com": "Google Drive", "gamebanana.com": "GameBanana" } as Record<string, string>)[host] ?? host;
  if (u.protocol !== "https:") throw { kind: "invalid", message: "gachamod can't download from that link: only links that start with https:// work" };
  if (/(^|\.)(patreon\.com|mega\.(nz|io)|nexusmods\.com|ko-fi\.com|mediafire\.com|gumroad\.com|boosty\.to|gamebanana\.com)$/.test(host)) return { site, page: link, files: [] };
  if (/\.(zip|7z|rar)$/i.test(last)) return { site, page: link, files: [{ name: last, url: link, size: 38 * 1024 * 1024, added: demoNow() - 4 * 86400 }] };
  if (!["GitHub", "GitLab", "Codeberg", "Hugging Face"].includes(site) || path.length < 2) return { site, page: link, files: [] };
  const repo = `https://${host}/${path[0]}/${path[1]}`;
  return { site, page: `${repo}/releases/tag/v1.2`, files: [`${path[1]}-v1.2.zip`, `${path[1]}-v1.2-no-hat.7z`].map((name, n) => ({ name, url: `${repo}/releases/download/v1.2/${name}`, size: (52 - n * 9) * 1024 * 1024, added: demoNow() - 9 * 86400 })) };
}

export function registerOnlineDemo() {
  registerDemo({
    direct_files: async ({ url }) => { await demoWait(500); return directFiles(String(url)); },
    queue_get: () => snapshot(),
    queue_add: ({ req }): QueueItem => {
      const r = req as QueueRequest;
      const dup = items.find((i) => i.req.game === r.game && i.req.fileId === r.fileId && (r.fileId > 0 || (!!r.url && i.req.url === r.url)) && !finished(i));
      const id = dup?.id ?? nextId++;
      if (dup?.paused) set(id, { state: "waiting" });
      if (!dup) items.push({ id, req: r, addedAt: demoNow(), finishedAt: null, state: "waiting" });
      pump();
      emit();
      return { ...items.find((i) => i.id === id)! };
    },
    library_get: async () => { await demoWait(900); return false; },
    queue_cancel: ({ id }) => {
      const i = items.find((x) => x.id === Number(id));
      if (!i) throw { kind: "invalid", message: "That download isn't in the list anymore" };
      if (i.state === "installing") throw { kind: "invalid", message: "It's being installed right now and will be done in a moment" };
      if (!finished(i)) { stop(i.id); chosen.delete(i.id); set(i.id, { state: "cancelled", staging: null }); }
      pump();
      emit();
    },
    queue_from_last_time: () => { if (told || !leftScene) return 0; told = true; pump(); emit(); return 3; },
    queue_pause: ({ ids }) => {
      for (const i of items) {
        if (!(ids as number[]).includes(i.id) || (i.state !== "downloading" && (i.state !== "waiting" || i.archive || i.req.localPath))) continue;
        stop(i.id);
        set(i.id, { state: "waiting", paused: { received: parts.get(i.id) ?? 0, total: i.req.size || null } });
      }
      pump();
      emit();
    },
    queue_resume: ({ ids }) => {
      for (const i of items) if ((ids as number[]).includes(i.id) && i.paused) set(i.id, { state: "waiting" });
      pump();
      emit();
    },
    queue_retry: ({ id }) => {
      const i = items.find((x) => x.id === Number(id));
      if (i?.offline) { gone = false; back = true; for (const x of items) if (x.offline) set(x.id, { state: "waiting" }); }
      if (i?.paused) set(i.id, { state: "waiting" });
      if (i && (i.state === "failed" || i.state === "cancelled" || i.elsewhere)) set(i.id, { state: "waiting" });
      pump();
      emit();
    },
    queue_retry_many: ({ ids }) => {
      const want = new Set((ids as number[]).map(Number));
      const again = items.filter((i) => want.has(i.id) && (i.state === "failed" || i.state === "cancelled"));
      if (!again.length) return;
      for (const i of again) set(i.id, { state: "waiting" });
      pump();
      emit();
    },
    queue_remove: ({ id }) => {
      const i = items.find((x) => x.id === Number(id));
      if (i?.state === "installing") throw { kind: "invalid", message: "It's being installed right now. Remove it once it's done" };
      if (i) { stop(i.id); chosen.delete(i.id); items = items.filter((x) => x.id !== i.id); }
      pump();
      emit();
    },
    queue_remove_many: ({ ids }) => {
      const want = new Set((ids as number[]).map(Number));
      let skipped = 0;
      const gone = new Set<number>();
      for (const i of items) {
        if (!want.has(i.id)) continue;
        if (i.state === "installing") { skipped++; continue; }
        stop(i.id);
        chosen.delete(i.id);
        gone.add(i.id);
      }
      if (gone.size) {
        items = items.filter((x) => !gone.has(x.id));
        pump();
        emit();
      }
      return { skipped };
    },
    queue_choose: ({ id, keys }) => {
      const i = items.find((x) => x.id === Number(id));
      const k = (keys as string[]) ?? [];
      if (!i || i.state !== "needsChoice") throw { kind: "invalid", message: "That download isn't waiting for a choice anymore" };
      if (!k.length) set(i.id, { state: "cancelled", staging: null });
      else { chosen.set(i.id, k); set(i.id, { state: "waiting" }); }
      pump();
      emit();
    },
    placed_by_hand: ({ game }) => (placedScene && !taken && game === "zzz" ? [{ name: "SoundBank_SFX_1.pck", path: "C:\\Games\\SoundBank_SFX_1.pck", goes: "sounds" }] : []),
    placed_add: ({ game }) => { taken = true; return { ...demoDb.mods.get(String(game))![0]!, name: "SoundBank_SFX_1" }; },
    fixes_loose: () => [],
    install_local: ({ game, paths, again }): InstallOutcome => {
      const list = (paths as string[]) ?? [];
      for (const p of list) {
        const fileName = p.split(/[\\/]/).pop() ?? p;
        items.push({
          id: nextId++, addedAt: demoNow(), finishedAt: null, state: "waiting",
          req: { game: String(game), gbModId: 0, fileId: 0, url: "", fileName, size: 0, localPath: p, meta: { name: fileName.replace(/\.(zip|7z|rar)$/i, ""), again: !!again } },
        });
      }
      pump();
      emit();
      const first = list[0]?.split(/[\\/]/).pop() ?? "";
      return { installed: [], needsChoice: null, notes: [list.length === 1 ? `Installing ${first}` : `Installing ${first} and ${list.length - 1} more`] };
    },
  });
}
