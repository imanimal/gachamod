// GameBanana mods in drags (ui/dnd.ts), and drags that leave the window.
// installNewest: a Browse mod dropped on a target is installed first, the way its card's main button does it
// (screens/browse/quickAction.ts): an installed copy that is up to date is used as it is, one with an update is
// updated, anything else gets its newest file through the download queue (a removed copy's settings come back as with
// Reinstall). One toast follows the download; the target gets the library ids it made.
// dragOut: Windows takes over a drag that left the window (src-tauri drag.rs, copy only): installed mods go as their
// folders, a GameBanana mod as its archive. The archive is fetched first (`fetchArchive`, kept a day under
// downloads/out); `useArchiveFetch` gives its progress to the mod's card and the drag's ghost. Owner: dnd.
import { useSyncExternalStore } from "react";
import { drag, errorText, installs, library, queue, type GameId, type QueueItem, type QueueSnapshot } from "./api";
import { bestFile, isAbort, modPage, queueLatest } from "./gamebanana";
import { t, tn } from "./i18n";
import { notesText } from "./notes";
import { held } from "./tauri";
import { showDownloads } from "./toastGo";
import { dismissToast, retoast, toast } from "../ui/toast";
import type { DragPayload } from "../ui/dnd";
import { noInstallNote, quietInstall } from "../screens/library/afterInstall";

// ── installing a Browse mod on drop ──

const finished = (i: QueueItem) => i.state === "done" || i.state === "failed" || i.state === "cancelled";

/** Follow a queue row to its end: the library ids it installed, or none when it was cancelled, removed or failed (the
 *  queue's own toast says why it failed). `step` hears how far a download is, 0..1, or null for the other stages. */
function follow(id: number, step: (part: number | null) => void): Promise<string[]> {
  return new Promise((resolve) => {
    let over = false;
    const offs: Array<() => void> = [];
    const stop = (ids: string[]) => { if (over) return; over = true; offs.forEach((f) => f()); resolve(ids); };
    const see = (s: QueueSnapshot) => {
      if (over) return;
      const it = s.items.find((i) => i.id === id);
      if (!it || it.state === "cancelled" || it.state === "failed") stop([]);
      else if (it.state === "done") stop(it.modIds);
      else step(it.state === "downloading" && it.total ? it.received / it.total : null);
    };
    offs.push(held(queue.onChange(see)));
    offs.push(held(queue.onProgress((list) => {
      const p = list.find((x) => x.id === id);
      if (!over && p?.received != null && p.total) step(p.received / p.total);
    })));
    queue.get().then(see).catch(() => stop([]));
  });
}

/** Install a GameBanana mod for a drop, like its card's main button, and return its library ids (none: nothing was
 *  installed, and a toast said why). Waits for the download; a file with several parts waits for the picker.
 *  `ownToast`: the install says what it did in its own toast (a target that only installs, Mods in the sidebar).
 *  Else the target's toast says it (library/afterInstall.ts takeInstallNote), so the install's toast stays away. */
export async function installNewest(game: GameId, gbModId: number, ownToast = false): Promise<string[]> {
  const [mods, snap] = await Promise.all([library.list(game), queue.get()]);
  const have = mods.filter((m) => m.source?.modId === gbModId);
  const update = have.find((m) => m.updateAvailable);
  if (have.length && !update) { const ids = have.map((m) => m.id); if (!ownToast) noInstallNote(ids); return ids; }
  const running = snap.items.find((i) => i.req.game === game && i.req.gbModId === gbModId && !finished(i));
  let item = running;
  try { item ??= await queueLatest(game, gbModId, update?.id) ?? undefined; } catch (e) { if (isAbort(e)) return []; throw e; }
  if (!item) { toast(t("The mod has no file to download"), true); return []; }
  if (!ownToast && !update) quietInstall(gbModId);
  const said = (part: number | null) => (part == null ? t("Installing the mod") : t("Downloading the mod: {pct}%", { pct: Math.floor(part * 100) }));
  let shown = said(null);
  const id = toast(shown, "info", showDownloads());
  let last = 0;
  const ids = await follow(item.id, (part) => {
    const text = said(part);
    // a retoast keeps it up; one a second is enough for the number
    if (text === shown && Date.now() - last < 2000) return;
    if (text !== shown && part != null && Date.now() - last < 1000) return;
    shown = text;
    last = Date.now();
    retoast(id, text, showDownloads());
  });
  dismissToast(id);
  const all = [...ids, ...have.filter((m) => m !== update).map((m) => m.id)];
  // an update says so by itself (App.tsx), never through afterInstall
  if (!ownToast && update) noInstallNote(all);
  return all;
}

/** Install files dropped from Explorer on a drag target (ui/DropZone.tsx) and return the library ids they made, once
 *  every one is in. */
export async function installFiles(game: GameId, paths: string[]): Promise<string[]> {
  const before = new Set((await queue.get()).items.map((i) => i.id));
  const out = await installs.local(game, paths);
  const want = new Set(paths);
  const rows = (await queue.get()).items.filter((i) => !before.has(i.id) && i.req.localPath && want.has(i.req.localPath));
  if (!rows.length) { if (out.notes.length) toast(out.notes.join(". ")); return []; }
  const id = toast(tn(rows.length, "Installing {n} mod", "Installing {n} mods"), "info", showDownloads());
  // the first note says what installs; the rest name the files that couldn't
  const skipped = out.notes.slice(1);
  if (skipped.length) toast(notesText(skipped), true);
  const ids = (await Promise.all(rows.map((r) => follow(r.id, () => {})))).flat();
  dismissToast(id);
  return ids;
}

// ── a GameBanana mod's archive, for a drag out ──

export interface ArchiveFetch {
  /** How far the download is, 0..1, null before the size is known. */
  part: number | null;
  /** Where the archive is once it's there. */
  path: string | null;
  error: string | null;
}

const fetches = new Map<number, ArchiveFetch>();
const running = new Map<number, Promise<string>>();
const subs = new Set<() => void>();
function put(gbModId: number, f: ArchiveFetch) { fetches.set(gbModId, f); subs.forEach((s) => s()); }

/** The archive's path once fetched, else null. */
export const archiveReady = (gbModId: number): string | null => fetches.get(gbModId)?.path ?? null;

/** Get a GameBanana mod's newest file to drag out of the window (once: a second call waits for the first). */
export function fetchArchive(game: GameId, gbModId: number): Promise<string> {
  const ready = archiveReady(gbModId);
  if (ready) return Promise.resolve(ready);
  const was = running.get(gbModId);
  if (was) return was;
  put(gbModId, { part: null, path: null, error: null });
  const p = (async () => {
    const mod = await modPage(gbModId);
    const file = mod ? bestFile(mod) : null;
    if (!file) throw new Error(t("The mod has no file to download"));
    const off = held(drag.onFetch((x) => {
      if (x.fileId !== file.id) return;
      const total = x.total ?? (file.size || null);
      put(gbModId, { part: total ? Math.min(1, x.received / total) : null, path: null, error: null });
    }));
    try {
      return await drag.fetch({ game, fileId: file.id, url: file.downloadUrl, fileName: file.name, md5: file.md5, size: file.size });
    } finally { off(); }
  })();
  running.set(gbModId, p);
  p.then((path) => put(gbModId, { part: 1, path, error: null }), (e) => put(gbModId, { part: null, path: null, error: errorText(e) }))
    .finally(() => running.delete(gbModId));
  return p;
}

/** A GameBanana mod's archive fetch for a drag out, null when none has started (this session). */
export function useArchiveFetch(gbModId: number): ArchiveFetch | null {
  return useSyncExternalStore((f) => { subs.add(f); return () => { subs.delete(f); }; }, () => fetches.get(gbModId) ?? null, () => null);
}

/** Read the archive fetch outside React (the drag's ghost). */
export const archiveFetch = (gbModId: number): ArchiveFetch | null => fetches.get(gbModId) ?? null;
export function onArchiveFetch(f: () => void): () => void { subs.add(f); return () => { subs.delete(f); }; }

// ── handing a drag to Windows ──

/** Whether Windows can take `p` right now: installed mods always, a GameBanana mod once its archive is here. */
export const outReady = (p: DragPayload): boolean => p.kind === "mods" || !!archiveReady(p.gbModId);

/** Hand the drag to Windows (copy only) and wait for the drop. True when something took the files. */
export async function dragOut(p: DragPayload): Promise<boolean> {
  if (p.kind === "mods") return drag.out(p.game, p.ids, []);
  const path = archiveReady(p.gbModId) ?? await fetchArchive(p.game, p.gbModId);
  try { return await drag.out(p.game, [], [path]); } catch (e) {
    // the archive is kept a day and gachamod can run longer (in the tray): the next drag gets it again
    fetches.delete(p.gbModId);
    subs.forEach((s) => s());
    throw e;
  }
}
