// Mods, Trash: every mod you removed, newest first. While its files are still on the PC (the app's trash, "trash.days"),
// Put back restores them at once and Delete removes them for good. After that only a short record is left, and
// Download again gets it from GameBanana; the backend brings back its name, character, tags, notes, options and
// profile places when it installs. Forget drops the record. The route value stays "archive".
// The copy an update replaced changes places with the new one when it's put back, so nothing is there twice.
// A mod with files still here and no GameBanana link can't be downloaded again, so deleting it follows
// "trash.unsourced": ask (Recycle Bin or delete for good, with Remember my choice), or do one without asking.
// Several can be selected (Ctrl+click, Shift+click, Ctrl+A) and put back, downloaded or deleted together from the bar
// that shows with a selection. A bar over the list filters it (files on the PC or a record only, character, when it was
// removed, size) and sorts it (when removed, size, name), the header's search included. Owner: LIBRARY area.
import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { errorEnglish, errorText, library, shell, type ArchiveEntry, type GameId } from "../../lib/api";
import { isAbort, queueLatest } from "../../lib/gamebanana";
import { record } from "../../lib/history";
import { useAdult } from "../../lib/adult";
import { pictureOf } from "./Preview";
import { useProgress } from "../../lib/progress";
import { unsourcedPref, useTrashDays, useUnsourced } from "../settings/automatic";
import { t, tn } from "../../lib/i18n";
import { go, onApp } from "../../lib/store";
import { held } from "../../lib/tauri";
import { oneAtATime } from "../../lib/rerun";
import type { MenuEntry } from "../../ui/ContextMenu";
import { Button, Checkbox, Confirm, Dialog, Empty, PageHeader, SearchField, Skeleton, Waiting, formatBytes, timeAgo } from "../../ui/kit";
import { Icon } from "../../ui/Icon";
import { CharLink, CreatorLink } from "../../ui/Links";
import { toast } from "../../ui/toast";
import { showDownloads } from "../../lib/toastGo";
import { publish } from "./data";
import { SelectionBar, ThumbList, ViewSwitch, useListView, type ThumbItem } from "./ThumbList";
import { updateInQueue } from "./actions";
import { useQueuedMods } from "../browse/cardQueue";
import { FolderLine, ListBar, ageFits, ageOptions, sizeFits, sizeOptions, sortList, sortOptions, useListState, type AgePick, type SizePick } from "../settings/ListTools";

const FORGET_AFTER = 7000;

/** "11/3/2026", or the time for files that go today. */
const untilWhen = (secs: number) => (secs - Date.now() / 1000 < 86400 ? new Date(secs * 1000).toLocaleTimeString(undefined, { hour: "numeric", minute: "2-digit" }) : new Date(secs * 1000).toLocaleDateString());
/** Files still on the PC and no GameBanana link: nothing can download them again. */
const unsourced = (e: ArchiveEntry) => e.trashId !== null && !e.source;

/** What a delete says when it's done: one mod, several, or the whole trash (`all`). */
function doneText(list: ArchiveEntry[], all: boolean, recycle: boolean): string {
  const binned = recycle ? list.filter(unsourced).length : 0;
  if (all) {
    return binned
      ? tn(binned, "Emptied the trash. {n} mod that isn't on GameBanana went to the Recycle Bin", "Emptied the trash. {n} mods that aren't on GameBanana went to the Recycle Bin")
      : t("Emptied the trash");
  }
  if (list.length > 1) {
    return binned
      ? tn(list.length, "Deleted {n} mod. The ones that aren't on GameBanana went to the Recycle Bin", "Deleted {n} mods. The ones that aren't on GameBanana went to the Recycle Bin")
      : tn(list.length, "Deleted {n} mod", "Deleted {n} mods");
  }
  return binned ? t("Moved the mod to the Recycle Bin") : t("Deleted the mod");
}

/** The page under Mods' header; `tabs` is the Installed/Trash switch, which goes first in the header's action row. */
export function Archive({ game, tabs }: { game: GameId; tabs: ReactNode }) {
  const adult = useAdult();
  const trashDays = useTrashDays();
  const mode = useUnsourced();
  const [items, setItems] = useState<ArchiveEntry[] | null>(null);
  const ls = useListState(`mods.trash:${game}`, { sort: "date-desc", f: { kept: "all", character: "all", age: "any" as AgePick, size: "any" as SizePick } });
  const [busy, setBusy] = useState<string | null>(null);
  // removed mods whose download is in the queue: they say so instead of offering Download again
  const queued = useQueuedMods(game);
  const stepOf = (e: ArchiveEntry) => (e.trashId === null && e.source ? queued.get(e.source.modId) : undefined);
  const [ask, setAsk] = useState<ArchiveEntry | null>(null);
  const [askAll, setAskAll] = useState(false);
  const [choose, setChoose] = useState<{ list: ArchiveEntry[]; all: boolean } | null>(null);
  const [view, setView] = useListView("mods.trash", "grid");
  const [leaving, setLeaving] = useState<Set<string>>(new Set());
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [askMany, setAskMany] = useState<ArchiveEntry[] | null>(null);
  const pending = useRef(new Map<string, number>());
  // Empty trash is deleting files: its button fills as each removed mod goes
  const [emptying, setEmptying] = useState(false);
  const emptyFill = useProgress(emptying && "archive_forget");

  const [error, setError] = useState<string | null>(null);
  // an install sends library-changed and library-refresh together: two reads at most
  const load = useMemo(() => oneAtATime(async () => {
    try { setItems(await library.archive(game)); setError(null); } catch (e) {
      // the backend command may be missing in an older build: an empty archive then. Any other failure is said
      if (/command \S+ not found|No demo handler/i.test(errorEnglish(e))) { setItems((x) => x ?? []); return; }
      setError(errorText(e));
    }
  }), [game]);
  useEffect(() => {
    setItems(null);
    setError(null);
    void load();
    const off = held(library.onChanged((p) => { if (p.game === game) void load(); }));
    const offApp = onApp((e) => { if (e.type === "library-refresh" && e.game === game) void load(); });
    return () => { off(); offApp(); };
  }, [game, load]);

  // forgetting waits a few seconds so the toast's Undo can stop it; leaving the screen does it at once. `recycle`
  // sends the files of mods with no GameBanana link to the Recycle Bin, `said` is the toast once it's done. Returns the
  // call, so Empty trash can stay busy until it ends.
  const commit = useCallback((keys: string[], recycle = false, said?: string) => {
    for (const k of keys) { window.clearTimeout(pending.current.get(k)); pending.current.delete(k); }
    if (!keys.length) return;
    return library.archiveForget(keys, recycle)
      .then(() => { if (said) toast(said); })
      .catch((e) => {
        toast(errorText(e), true);
        setLeaving((s) => { const n = new Set(s); keys.forEach((k) => n.delete(k)); return n; });
      })
      .finally(() => void load());
  }, [load]);
  useEffect(() => () => { const keys = [...pending.current.keys()]; if (keys.length) commit(keys); }, [commit]);

  /** Delete entries now, files and all. */
  const drop = (list: ArchiveEntry[], all: boolean, recycle: boolean) => {
    const keys = list.map((x) => x.key);
    setLeaving((s) => { const n = new Set(s); keys.forEach((k) => n.add(k)); return n; });
    const job = commit(keys, recycle, doneText(list, all, recycle));
    if (all && job) { setEmptying(true); void job.finally(() => setEmptying(false)); }
  };

  /** Records only (no files): they go after a few seconds, so the toast's Undo can keep them. */
  const forgetLater = (list: ArchiveEntry[]) => {
    const keys = list.map((e) => e.key);
    if (!keys.length) return;
    setLeaving((s) => { const n = new Set(s); keys.forEach((k) => n.add(k)); return n; });
    for (const k of keys) pending.current.set(k, window.setTimeout(() => commit([k]), FORGET_AFTER));
    toast(keys.length === 1 ? t("Took the mod off the list") : tn(keys.length, "Took {n} mod off the list", "Took {n} mods off the list"), false, {
      label: t("Undo"),
      run: () => {
        for (const k of keys) { window.clearTimeout(pending.current.get(k)); pending.current.delete(k); }
        setLeaving((s) => { const n = new Set(s); keys.forEach((k) => n.delete(k)); return n; });
      },
    });
  };
  const forget = (e: ArchiveEntry) => {
    if (e.trashId === null) forgetLater([e]);
    else if (!unsourced(e)) setAsk(e);
    else if (mode === "ask") setChoose({ list: [e], all: false });
    else drop([e], false, mode === "recycle");
  };
  /** Delete the selected: records go at once with Undo; files are asked about like one mod's, once for all of them. */
  const forgetMany = (list: ArchiveEntry[]) => {
    setPicked(new Set());
    forgetLater(list.filter((e) => e.trashId === null));
    const files = list.filter((e) => e.trashId !== null);
    if (!files.length) return;
    if (files.length === 1) { forget(files[0]!); return; }
    if (mode === "ask" && files.some(unsourced)) setChoose({ list: files, all: false });
    else setAskMany(files);
  };
  /** Put back the selected that have files, and download again the ones that can be, one after another. */
  const bringBack = async (list: ArchiveEntry[]) => {
    setPicked(new Set());
    for (const e of list) if (e.trashId !== null || e.source) await reinstall(e);
  };
  const emptyTrash = () => {
    if (items && mode === "ask" && items.some(unsourced)) setChoose({ list: items, all: true });
    else setAskAll(true);
  };
  const deleteTip = (e: ArchiveEntry) =>
    !unsourced(e) || mode === "delete" ? t("Deletes the files from your PC and forgets the settings")
      : mode === "recycle" ? t("Moves the files to the Recycle Bin and forgets the settings")
      : t("Forgets it and the settings. You choose whether the files go to the Recycle Bin or are deleted for good");

  const reinstall = async (e: ArchiveEntry) => {
    setBusy(e.key);
    try {
      if (e.trashId !== null) {
        const swaps = e.reason === "replaced" && (await library.list(game)).some((m) => m.id === e.modId);
        const ch = await library.trashRestore(e.trashId);
        publish(game, ch);
        let ids = ch.changed.map((m) => m.id);
        const fromTrash = async () => {
          const tr = (await library.trash(game)).find((x) => ids.includes(x.modId));
          if (!tr) throw new Error(t("The mod's files aren't in the trash anymore"));
          const c = await library.trashRestore(tr.id);
          publish(game, c);
          ids = c.changed.map((m) => m.id);
        };
        record({
          label: t("Put back {mod}", { mod: e.name }),
          brief: t("Put the mod back"),
          undo: swaps ? fromTrash : async () => { const c = await library.remove(game, ids); publish(game, c); },
          redo: fromTrash,
        });
        void load();
      } else if (e.source) {
        const item = await queueLatest(game, e.source.modId, undefined, e.source.fileName);
        if (item) toast(t("Downloading the mod. The settings come back when it installs"), false, showDownloads());
        else toast(t("The mod has no files left on GameBanana"), true);
      } else {
        toast(t("The mod's files are gone and it didn't come from GameBanana, so there's nothing to download"), true);
      }
    } catch (err) { if (!isAbort(err)) toast(errorText(err), true); }
    finally { setBusy(null); }
  };

  const showFiles = (e: ArchiveEntry) => { if (e.path) shell.openPath(e.path).catch((err) => toast(errorText(err), true)); };

  const menu = (e: ArchiveEntry, s = stepOf(e), q = s && updateInQueue(s)): MenuEntry[] => [
    { header: e.name },
    q ? { label: q.label, icon: q.icon, title: q.title, onClick: q.run }
      : { label: e.trashId !== null ? t("Put back") : t("Download again"), icon: "undo", disabled: e.trashId === null && !e.source, onClick: () => void reinstall(e) },
    e.trashId !== null && !!e.path && { label: t("Open folder"), icon: "folder", title: t("Shows the removed mod's files in File Explorer"), onClick: () => showFiles(e) },
    !!e.character && { label: t("Open {name}'s page", { name: e.character! }), icon: "characters", onClick: () => go({ view: "library", character: e.character! }) },
    e.source && { label: t("View on GameBanana"), icon: "browse", onClick: () => go({ view: "browse", modId: e.source!.modId }) },
    "-",
    e.trashId !== null
      ? { label: t("Delete"), icon: "trash", danger: true, title: deleteTip(e), onClick: () => forget(e) }
      : { label: t("Remove from list"), icon: "x", danger: true, title: t("Takes the mod off this list and deletes the saved settings"), onClick: () => forget(e) },
  ];

  const words = ls.q.trim().toLowerCase().split(/\s+/).filter(Boolean);
  const chars = [...new Set((items ?? []).map((e) => e.character ?? ""))].sort((a, b) => a.localeCompare(b));
  const shown = sortList((items ?? []).filter((e) => {
    if (leaving.has(e.key)) return false;
    if (ls.f.kept !== "all" && (e.trashId !== null) !== (ls.f.kept === "files")) return false;
    if (ls.f.character !== "all" && (e.character ?? "") !== ls.f.character) return false;
    if (!ageFits(e.removedAt, ls.f.age) || !sizeFits(e.sizeBytes, ls.f.size)) return false;
    const hay = `${e.name} ${e.character ?? ""} ${e.tags.join(" ")} ${e.source?.submitter ?? ""} ${e.path ?? ""}`.toLowerCase();
    return words.every((w) => hay.includes(w));
  }), ls.sort, { size: (e) => e.sizeBytes, date: (e) => e.removedAt, name: (e) => e.name });
  // the selection only holds mods that are showing
  const sel = shown.filter((e) => picked.has(e.key));
  const back = sel.filter((e) => e.trashId !== null), down = sel.filter((e) => e.trashId === null && !!e.source && !stepOf(e));

  const tileOf = (e: ArchiveEntry): ThumbItem => {
    const files = e.trashId !== null;
    const queuedStep = stepOf(e);
    const step = queuedStep && updateInQueue(queuedStep);
    // what the Files on PC or Files deleted tag means, also in the item's tip so keyboard and controller users see it
    const kept = !files
      ? t("The mod's files were deleted from your PC. Only the name, settings, and GameBanana link are kept, so Download again gets it back with the settings")
      : e.filesUntil
        ? t("The mod's files are still on your PC until {date}. Put back restores them as they were", { date: untilWhen(e.filesUntil) })
        : t("The mod's files are still on your PC. Put back restores them as they were");
    return {
      key: e.key,
      title: e.name,
      tip: files ? t("{mod}. {kept}. Enter puts it back", { mod: e.name, kept }) : t("{mod}. {kept}. Enter downloads it again", { mod: e.name, kept }),
      keys: (k) => {
        // Delete: the selection when this one is in it, else this one
        if (k.key === "Delete" && !k.ctrlKey && !k.altKey && !k.metaKey) { k.preventDefault(); if (picked.has(e.key) && sel.length > 1) forgetMany(sel); else forget(e); return true; }
        if (k.key !== "Enter" || !(files || e.source)) return false;
        k.preventDefault(); void reinstall(e); return true;
      },
      menu: () => menu(e),
      picture: { ...pictureOf(e, adult), icon: "archive" },
      badge: <span className={`badge ${files ? "t-ok" : "t-muted"}`} title={kept}><Icon name={files ? "folder" : "archive"} />{files ? t("Files on PC") : t("Files deleted")}</span>,
      sub: <>
        {e.character ? <CharLink game={game} name={e.character} /> : t("No character")}
        {e.source?.submitter && <> · <CreatorLink name={e.source.submitter} modId={e.source.modId} /></>}
        {files && <FolderLine path={e.path} />}
      </>,
      meta: <>
        <span title={new Date(e.removedAt * 1000).toLocaleString()}><Icon name="clock" />{e.reason === "replaced" ? t("Replaced {when}", { when: timeAgo(e.removedAt) }) : t("Removed {when}", { when: timeAgo(e.removedAt) })}</span>
        {files && e.sizeBytes > 0 && (e.path
          ? <button type="button" className="link-btn" title={t("Space the files take on your PC. Click to open the folder")} onClick={() => showFiles(e)}>{formatBytes(e.sizeBytes)}</button>
          : <span title={t("Space the files take on your PC")}>{formatBytes(e.sizeBytes)}</span>)}
        {e.hasOptions && <span title={t("The mod's option values are saved")}><Icon name="sliders" /></span>}
      </>,
      actions: <>
        {step
          ? <Button size="sm" icon={step.icon} title={step.title} onClick={step.run}>{step.label}</Button>
          : <Button size="sm" variant="primary" icon={files ? "undo" : "downloads"} busy={busy === e.key} disabled={!files && !e.source}
              title={files ? t("Puts the files back in the Mods folder") : e.source ? t("Downloads it from GameBanana again, with the settings") : t("The files were deleted and the mod has no GameBanana link")}
              onClick={() => void reinstall(e)}>{busy === e.key && !files ? t("Finding file") : files ? t("Put back") : t("Download again")}</Button>}
        {files
          ? <Button size="sm" variant="ghost" onClick={() => forget(e)} title={deleteTip(e)}>{t("Delete")}</Button>
          : <Button size="sm" variant="ghost" onClick={() => forget(e)} title={t("Takes the mod off this list and deletes the saved settings")}>{t("Remove from list")}</Button>}
      </>,
    };
  };

  return (
    <>
    <PageHeader title={t("Mods")} icon="mods" sub={t("Mods you removed")}
      actions={<>{tabs}<SearchField value={ls.q} onChange={ls.setQ} placeholder={t("Search removed mods")} className="library-search" /><ViewSwitch value={view} onChange={setView} /></>} />
    <div className="archive">
      {!error && items !== null && items.length > 0 && (
        <div className="archive-top">
          <span className="hint archive-hint">
            {trashDays > 0
              ? tn(trashDays, "Files of removed mods stay on your PC for {n} day, then they're deleted.", "Files of removed mods stay on your PC for {n} days, then they're deleted.")
              : mode === "delete" ? t("Removing a mod deletes the files.") : t("Removing a mod deletes the files, or moves them to the Recycle Bin when it isn't on GameBanana.")}
          </span>
          <Button size="sm" variant="ghost" icon="trash" busy={emptying} progress={emptyFill} title={t("Deletes every removed mod's files and saved settings")}
            onClick={emptyTrash}>{t("Empty trash")}</Button>
          <Button size="sm" variant="ghost" icon="settings" title={t("Keep removed mods' files (Settings, Trash and removed mods)")}
            onClick={() => go({ view: "settings", section: "set-trash-days" })}>{trashDays > 0 ? t("Change") : t("Keep files")}</Button>
        </div>
      )}
      {!error && items !== null && items.length > 1 && (
        <ListBar q={ls.q} sort={ls.sort} onSort={ls.setSort} sorts={sortOptions(["date", "size", "name"])} filtered={ls.filtered} onClear={ls.clear} filters={[
          { value: ls.f.kept, onChange: (v) => ls.setF("kept", v), title: t("Files still on the PC or deleted"), options: [
            { value: "all", label: t("All removed mods") }, { value: "files", label: t("Files on PC") }, { value: "record", label: t("Files deleted") }] },
          { value: ls.f.character, onChange: (v) => ls.setF("character", v), title: t("Character"),
            options: [{ value: "all", label: t("All characters") }, ...chars.map((c) => ({ value: c, label: c || t("No character") }))] },
          { value: ls.f.age, options: ageOptions(), onChange: (v) => ls.setF("age", v as AgePick), title: t("Removed") },
          { value: ls.f.size, options: sizeOptions(), onChange: (v) => ls.setF("size", v as SizePick), title: t("Size") },
        ]} />
      )}
      {error ? (
        <Empty icon="warn" title={t("Couldn't read the trash")}
          actions={<Button icon="refresh" onClick={() => void load()} title={t("Reads the trash again")}>{t("Try again")}</Button>}>{error}</Empty>
      ) : items === null ? (
        <Waiting what={t("Reading the trash")}>
          <div className={view === "grid" ? "tiles archive-grid" : "tl-rows"}>{Array.from({ length: 4 }, (_, i) => <Skeleton key={i} className={view === "grid" ? "mod-card-skel" : "tl-skel"} />)}</div>
        </Waiting>
      ) : !shown.length ? (
        <Empty icon="trash" title={items.length ? t("Nothing matches") : t("The trash is empty")}
          actions={items.length && (ls.filtered || ls.q) ? <Button icon="x" onClick={ls.clear} title={t("Shows the whole list again")}>{t("Clear filters")}</Button> : undefined}>
          {items.length ? null : t("Mods you remove show up here.")}
        </Empty>
      ) : (
        <ThumbList items={shown.map(tileOf)} view={view} label={t("Removed mods")} className="archive-list" min="13.5rem"
          selected={picked} onSelect={setPicked} page={60} reset={ls.key} />
      )}
      <SelectionBar count={sel.length} onClear={() => setPicked(new Set())}>
          {back.length > 0 && (
            <Button size="sm" variant="primary" icon="undo" onClick={() => void bringBack(back)}
              title={tn(back.length, "Puts the files of {n} mod back in the Mods folder", "Puts the files of {n} mods back in the Mods folder")}>
              {back.length === sel.length ? t("Put back") : t("Put back {n}", { n: back.length })}
            </Button>
          )}
          {down.length > 0 && (
            <Button size="sm" variant={back.length ? "secondary" : "primary"} icon="downloads" onClick={() => void bringBack(down)}
              title={tn(down.length, "Downloads {n} mod from GameBanana again, with the settings", "Downloads {n} mods from GameBanana again, with the settings")}>
              {down.length === sel.length ? t("Download again") : t("Download {n} again", { n: down.length })}
            </Button>
          )}
          <Button size="sm" variant="danger" icon="trash" onClick={() => forgetMany(sel)}
            title={t("Deletes the files still on your PC and the saved settings")}>{t("Delete")}</Button>
      </SelectionBar>
      {askMany && (
        <Confirm danger yes={t("Delete")} title={tn(askMany.length, "Delete {n} removed mod?", "Delete {n} removed mods?")}
          onYes={() => drop(askMany, false, mode === "recycle")} onClose={() => setAskMany(null)}>
          {t("Their files are still on your PC. This deletes them and the saved settings, and can't be undone.")}
          {mode === "recycle" && askMany.some(unsourced) && <>{" "}{t("Files of mods that aren't on GameBanana go to the Recycle Bin instead.")}</>}
        </Confirm>
      )}
      {askAll && items && (
        <Confirm danger yes={t("Empty trash")} title={tn(items.length, "Delete all {n} removed mod?", "Delete all {n} removed mods?")}
          onYes={() => drop(items, true, mode === "recycle")} onClose={() => setAskAll(false)}>
          {t("This deletes their files still on your PC and their saved settings, so Download again can't bring them back as they were. It can't be undone.")}
          {mode === "recycle" && items.some(unsourced) && <>{" "}{t("Files of mods that aren't on GameBanana go to the Recycle Bin instead.")}</>}
        </Confirm>
      )}
      {ask && (
        <Confirm danger yes={t("Delete")} title={t("Delete {mod}?", { mod: ask.name })} onYes={() => drop([ask], false, false)} onClose={() => setAsk(null)}>
          {t("The mod's files are still on your PC. This deletes them and the saved settings, and can't be undone.")}
        </Confirm>
      )}
      {choose && (
        <RecycleChoice list={choose.list} all={choose.all} onClose={() => setChoose(null)}
          onChoose={(recycle) => drop(choose.list, choose.all, recycle)} />
      )}
    </div>
    </>
  );
}

/** Deleting mods whose files nothing can download again: Recycle Bin or delete for good. Remember my choice saves it
 *  as "trash.unsourced", which Settings, Trash and removed mods can change; without it this asks again next time. */
function RecycleChoice({ list, all, onChoose, onClose }:
  { list: ArchiveEntry[]; all: boolean; onChoose: (recycle: boolean) => void; onClose: () => void }) {
  const [remember, setRemember] = useState(false);
  const pick = (recycle: boolean) => {
    if (remember) void unsourcedPref.set(recycle ? "recycle" : "delete");
    onChoose(recycle);
    onClose();
  };
  const lost = list.filter(unsourced).length;
  const many = all || list.length > 1;
  const title = all ? tn(list.length, "Delete all {n} removed mod?", "Delete all {n} removed mods?")
    : many ? tn(list.length, "Delete {n} removed mod?", "Delete {n} removed mods?") : t("Delete {mod}?", { mod: list[0]?.name ?? "" });
  return (
    <Dialog title={title} size="sm" onClose={onClose} footer={<>
      <Button variant="ghost" onClick={onClose}>{t("Cancel")}</Button>
      <Button variant="ghost" onClick={() => pick(false)} title={t("Deletes the files now. Nothing can bring them back")}>{t("Delete for good")}</Button>
      {/* the safe answer has the focus, so a stray Enter or A press keeps the files */}
      <Button variant="primary" autoFocus onClick={() => pick(true)} title={t("You can restore the files from the Recycle Bin until you empty it")}>{t("Move to Recycle Bin")}</Button>
    </>}>
      <div className="lib-say">
        <p>
          {many
            ? <>{tn(lost, "{n} of them isn't on GameBanana, so it can't be downloaded again.", "{n} of them aren't on GameBanana, so they can't be downloaded again.")}
              {" "}{t("Move those files to the Recycle Bin, or delete them for good? The other removed mods and every saved setting are deleted either way.")}</>
            : t("{mod} isn't on GameBanana, so it can't be downloaded again. Move the files to the Recycle Bin, or delete them for good?", { mod: list[0]?.name ?? "" })}
        </p>
        <p>
          <Checkbox checked={remember} onChange={setRemember} label={t("Remember my choice")}
            title={t("Stops asking and does the same next time")} />
        </p>
        <Button size="sm" variant="ghost" icon="settings" title={t("Opens Settings, Trash and removed mods")}
          onClick={() => { onClose(); go({ view: "settings", section: "set-trash-unsourced" }); }}>{t("Open setting")}</Button>
      </div>
    </Dialog>
  );
}
