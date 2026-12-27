// Settings › Storage: where disk space goes. The total, a breakdown by category, game or character, the biggest mods,
// mods installed twice, Mods cleanup, the backups, and a few cleaning suggestions that show only when they would free a
// fair amount and stay hidden once dismissed (a button brings them back). Mod sizes come from the library at once; the
// rest is measured right after in the background (gacha-core storage.rs), with how far it is shown in place, starting
// when the page first shows (or a search draws a panel), not when Settings opens. Pause stops it for now, and the page
// measures again the next time it shows, also when the report is old. The report lives for the session, and mod
// changes anywhere update it. Every list has a search, filters that fit it and a sort (ListTools.tsx).
// Everything gachamod keeps has a row here with a size, what it is and a button that opens it; what gachamod can
// make again has a Clear, and the author's copies of changed mod files can be cleared after a question.
// Mods cleanup (CleanupPanel) lists mods to clear with why, and holds "Clear unused mods after", whose daily run the
// window asks for once after it starts (`cleanupAtStart`). Owner: SYSTEM area.
import { useEffect, useMemo, useState, useSyncExternalStore } from "react";
import { Badge, Button, Confirm, IconButton, Panel, Progress, Segmented, Select, Spinner, Toggle, Waiting, formatBytes, timeAgo, type ButtonVariant } from "../../ui/kit";
import { Icon, type IconName } from "../../ui/Icon";
import { toast } from "../../ui/toast";
import { pictureOf } from "../library/Preview";
import { useAdult } from "../../lib/adult";
import { SelectionBar, ThumbList, ViewSwitch, matchesSearch, useListView, type ThumbItem } from "../library/ThumbList";
import { about, backups, dev, errorText, library, shell, storage, type BackupEntry, type GameId, type ModEntry, type ModStates, type StorageCategory, type StorageClearKind, type StorageDuplicate, type StorageItem, type StorageMod, type StorageReport, type StorageStep } from "../../lib/api";
import { FolderLine, ListBar, ageFits, ageOptions, sizeFits, sizeOptions, sortList, sortOptions, useListState, type AgePick, type SizePick } from "./ListTools";
import { cacheBytes, cacheCount, clearCaches } from "../../lib/cacheKeys";
import { pref } from "../../lib/prefs";
import { SetRow } from "./parts";
import { held } from "../../lib/tauri";
import { useProgress } from "../../lib/progress";
import { allGames, emitApp, go, goIn, useGames } from "../../lib/store";
import { showDownloads } from "../../lib/toastGo";
import { openProblems } from "../library/problemsPlace";
import { record } from "../../lib/history";
import { HOLD } from "../../lib/activity";
import { registerCommands } from "../../lib/search";
import { onPublish, publish, putStates, removeMods, searchWords } from "../library/data";
import { removeWords, useTrashDays, useUnsourced } from "./automatic";
import { gameName, gameShort } from "../../lib/games";
import { stops, t, tb, tn } from "../../lib/i18n";
import "./storage.css";

// ── the report, shared by the page's panels for the session ──

/** `error`: why the library couldn't be read, while there's no report to show. */
interface State { report: StorageReport | null; measuring: boolean; step: StorageStep | null; error: string | null }
let state: State = { report: null, measuring: false, step: null, error: null };
const subs = new Set<() => void>();
const setState = (p: Partial<State>) => { state = { ...state, ...p }; subs.forEach((f) => f()); };
const useStorage = () => useSyncExternalStore((f) => { subs.add(f); return () => subs.delete(f); }, () => state);
const patchReport = (f: (r: StorageReport) => StorageReport) => { if (state.report) setState({ report: f(state.report) }); };

let scope: GameId | "all" = "all";
const scopeSubs = new Set<() => void>();
const setScope = (s: GameId | "all") => { scope = s; scopeSubs.forEach((f) => f()); };
const useScope = () => useSyncExternalStore((f) => { scopeSubs.add(f); return () => scopeSubs.delete(f); }, () => scope);

/** Pause was pressed: the full measure that runs now stops, and the next time the page shows it measures again. */
let paused = false;
/** A report older than this is measured again when the page shows. */
const STALE_SECS = 10 * 60;
const needsMeasure = () => !state.measuring && (!state.report || !state.report.complete || Date.now() / 1000 - state.report.measuredAt > STALE_SECS);

// what the window keeps in saved page data (lib/cacheKeys.ts), shown as a row
let browserBytes = -1;
const browserSubs = new Set<() => void>();
const browserSnapshot = () => (browserBytes < 0 ? (browserBytes = cacheBytes()) : browserBytes);
const refreshBrowser = () => { browserBytes = cacheBytes(); browserSubs.forEach((f) => f()); };
const useBrowserBytes = () => useSyncExternalStore((f) => { browserSubs.add(f); return () => browserSubs.delete(f); }, browserSnapshot);

/** Thumbnails and .gmod previews that were made a long time ago go at start (backend setting "storage.trim"). */
const trimPref = pref<boolean>("storage.trim", true, (r) => (r === "1" ? true : r === "0" ? false : undefined), (v) => (v ? "1" : "0"));

/** The most the window's cache may take, in MB, or "auto" for WebView2's own size. src-tauri lib.rs reads it before the
 *  window opens (gacha-core storage::window_cache_limit), so a change counts from the next start. */
type CacheLimit = "auto" | "500" | "250" | "100";
const CACHE_LIMITS: CacheLimit[] = ["auto", "500", "250", "100"];
const cacheLimitPref = pref<CacheLimit>("storage.window-cache", "250", (r) => CACHE_LIMITS.find((x) => x === r), (v) => v);

/** Read the library's sizes at once, then measure everything else in the background. One measure runs at a time. A
 *  paused measure keeps the full report from before, when there is one, over the part it got to. */
async function measure() {
  if (state.measuring) return;
  paused = false;
  setState({ measuring: true, step: null, error: null });
  refreshBrowser();
  void loadBackups();
  const off = held(storage.onProgress((step) => setState({ step })));
  try {
    if (!state.report) setState({ report: await storage.measure(false) });
    if (!paused) {
      const full = await storage.measure(true);
      if (full.complete || !state.report?.complete) setState({ report: full });
    }
  } catch (e) {
    // with nothing measured the panels say why in place of the wait; with a report the toast does
    if (state.report) toast(errorText(e), true); else setState({ error: errorText(e) });
  }
  finally { off(); setState({ measuring: false, step: null }); }
}

const pause = () => { paused = true; storage.cancel().catch(() => {}); };

/** The report. A panel drawn by itself (search results draw them one at a time) measures when it shows; the Storage
 *  page's own panels (`onPage`) wait for the page to show (`storageShown`), since Settings draws every page at once. */
function useReport(onPage?: boolean) {
  const s = useStorage();
  useEffect(() => { if (!onPage && needsMeasure()) void measure(); }, [onPage]);
  return s;
}

/** Settings shows a page: the Storage page measures when it shows without a full, recent report. */
export function storageShown(page: string | null) {
  if (page === "disk" && needsMeasure()) void measure();
}

/** How far the background measure is, in place: what it reads now, a bar, and Pause. */
function MeasureLine({ step }: { step: StorageStep | null }) {
  const value = step && step.total > 1 ? step.done / step.total : null;
  return (
    <div className="st-wait" role="status" aria-live="polite" title={t("This runs in the background. The rest of gachamod works meanwhile")}>
      <Spinner />
      <span className="st-wait-t">{stepText(step)}<span className="hint">{t("In the background")}</span></span>
      <Progress value={value} label={t("How far the measure is")} />
      <Button size="sm" variant="ghost" onClick={pause} title={t("Stops for now. Storage measures again the next time you open it")}>{t("Pause")}</Button>
    </div>
  );
}

const fromEntry = (m: ModEntry): StorageMod => ({ id: m.id, game: m.game, name: m.name, character: m.character, enabled: m.enabled || !!m.standby, bytes: m.sizeBytes,
  files: m.fileCount, path: m.path, installedAt: m.installedAt, preview: m.preview, thumb: m.thumb ?? null, nsfw: m.nsfw });

// mods removed, put back, toggled or renamed anywhere keep the report right
onPublish((game, change) => patchReport((r) => {
  const gone = new Set(change.removed);
  const mods = r.mods.filter((m) => !(m.game === game && gone.has(m.id)));
  for (const e of change.changed) {
    const i = mods.findIndex((m) => m.id === e.id);
    if (i >= 0) mods[i] = fromEntry(e); else mods.push(fromEntry(e));
  }
  mods.sort((a, b) => b.bytes - a.bytes);
  // groups stay: the panel shows only copies still in the list, so a copy put back with Undo shows again
  return { ...r, mods };
}));

/** The report's items with each game's "mods-on" and "mods-off" worked out from the mods as they are now. */
function liveGames(r: StorageReport) {
  return r.games.map((g) => {
    const mine = r.mods.filter((m) => m.game === g.game);
    const others = g.items.filter((i) => i.key !== "mods-on" && i.key !== "mods-off");
    const path = g.items.find((i) => i.key === "mods-on" || i.key === "mods-off")?.path ?? null;
    const mods: StorageItem[] = ([["mods-on", true], ["mods-off", false]] as const).map(([key, on]) => {
      const list = mine.filter((m) => m.enabled === on);
      return { key, category: on ? "on" : "off", bytes: list.reduce((s, m) => s + m.bytes, 0), count: list.length, path, name: null };
    });
    const items = [...mods, ...others].filter((i) => i.bytes > 0 || i.count > 0);
    return { game: g.game, items, bytes: items.reduce((s, i) => s + i.bytes, 0) };
  });
}

// ── words ──

const CATEGORIES: StorageCategory[] = ["on", "off", "trash", "downloads", "backups", "loader", "others", "app"];

function categoryLabel(c: StorageCategory): string {
  switch (c) {
    case "on": return t("Mods that are on");
    case "off": return t("Mods that are off");
    case "trash": return t("Trash");
    case "downloads": return t("Downloads");
    case "backups": return t("Backups");
    case "loader": return t("Mod loaders, caches, and logs");
    case "others": return t("Mods in other managers");
    case "app": return t("gachamod data");
  }
}

function categoryTip(c: StorageCategory): string {
  switch (c) {
    case "on": return t("Mod folders the game loads");
    case "off": return t("Mod folders that are turned off. The game skips them, but they stay on disk");
    case "trash": return t("Removed mods whose files are kept for a while, so Put back works without downloading");
    case "downloads": return t("Archives kept after installing, and downloads that didn't finish");
    case "backups": return t("Copies gachamod keeps so a change can be undone: mod files from before a fix, key change, or in-game switch; the author's copy of each mod file it changed; daily copies of the database; and settings from before an import");
    case "loader": return t("XXMI Launcher, each game's mod loader folder, the shader cache, frame dumps, 3DMigoto log, and the in-game menu's pictures");
    case "others": return t("Mods another mod manager keeps outside the Mods folder, which gachamod doesn't list");
    case "app": return t("The database, picture thumbnails and other caches, logs, extensions and the data they save, fix tools, game icons, profile pictures, the GameBanana sign-in, AI helper files, what No Reload Mod Manager left, and the window's cache");
  }
}

function itemLabel(i: StorageItem): string {
  switch (i.key) {
    case "mods-on": return t("Mods that are on");
    case "mods-off": return t("Mods that are off");
    case "trash": return t("Removed mods");
    case "archives": return t("Downloaded archives");
    case "parts": return t("Unfinished downloads");
    case "backups": return t("Backups");
    case "fixers": return t("Fix tools");
    case "shader-cache": return t("Shader cache");
    case "frame-dumps": return t("Frame dumps");
    case "log": return t("3DMigoto log");
    case "live-menu": return t("In-game menu pictures");
    case "originals": return t("Original mod files");
    case "loader": return t("Loader files");
    case "others": return i.name ?? t("Another mod manager");
    case "database": return t("Database");
    case "thumbs": return t("Picture thumbnails");
    case "cache": return t("Other caches");
    case "logs": return t("gachamod logs");
    case "staging": return t("Unpacked downloads");
    case "extensions": return t("Extensions");
    case "extensions-trash": return t("Removed extensions");
    case "extension-data": return t("Extension data");
    case "archive": return t("Pictures of removed mods");
    case "media": return t("Profile pictures");
    case "icons": return t("Game icons");
    case "ai": return t("AI helper files");
    case "login": return t("GameBanana sign-in");
    case "setup": return t("XXMI install downloads");
    case "nrmm-trash": return t("No Reload Mod Manager leftovers");
    case "webview": return t("Window cache");
    case "webview-data": return t("Window data");
    case "browser-cache": return t("Saved online data");
    case "xxmi": return t("XXMI Launcher");
    default: return i.name ?? t("Other files");
  }
}

function itemTip(i: StorageItem, game: GameId | null): string | undefined {
  switch (i.key) {
    case "trash": return t("Files of removed mods kept for the days set in Settings, Mods");
    case "archives": return t("Archives kept after installing. Settings, Downloads decides whether they stay");
    case "parts": return t("Downloads that stopped part way. Retry in Downloads picks them up");
    case "backups": return game
      ? t("Copies of mod files from before a fix, key change, or in-game switch, so the change can be undone")
      : t("Daily copies of gachamod's database, settings from before an import, and old data a reset moved aside");
    case "shader-cache": return t("The game rebuilds it on the next start");
    case "frame-dumps": return t("FrameAnalysis folders a frame dump made while making a mod");
    case "log": return t("A high log level makes this file grow on every start");
    case "live-menu": return t("Pictures for the skin menu in game. They're made again when needed");
    case "originals": return t("The author's copy of each mod file gachamod changed. Put back original files uses them. They stay until the mod's record is deleted for good, or you clear them");
    case "loader": return t("ShaderFixes, d3dx.ini, and the loader's dll files. The game needs these");
    case "others": return t("Mods this manager keeps outside the Mods folder");
    case "staging": return t("Files unpacked from an archive while it installs. Left over when an install stopped part way");
    case "thumbs": return t("Small copies of mod pictures, so lists load fast. They're made again when a mod shows. Ones older than 60 days are deleted at start");
    case "cache": return t("Pictures taken out of .gmod files for their preview. They're taken out again when a file is opened. Ones older than 30 days are deleted at start");
    case "database": return t("Your library, settings, and profiles. Daily copies are under Backups");
    case "logs": return t("gachamod's logs and crash files");
    case "extensions": return t("The extensions you installed");
    case "extensions-trash": return t("A removed or replaced extension waits here for 14 days, so Undo in Extensions can bring it back");
    case "extension-data": return t("What extensions saved, like their settings");
    case "ai": return t("The API keys you pasted and the files of AI runs");
    case "login": return t("Your saved GameBanana sign-in. Signing out deletes it");
    case "setup": return t("Files the XXMI Launcher install downloads while it runs. The install deletes them when it finishes");
    case "nrmm-trash": return t("Everything No Reload Mod Manager made, moved here when gachamod took over the mods from it. Kept in case you want the files back");
    case "archive": return t("A small copy of each removed mod's picture, kept with the mod's record in Mods, Trash");
    case "media": return t("Banner pictures that profiles brought in from .gmod files");
    case "icons": return t("Each game's icon, taken from the game's exe. It's taken again when needed. The icons of desktop quickstart shortcuts stay");
    case "fixers": return t("Fix tools gachamod downloaded to repair mods. They download again when a mod needs one");
    case "webview": return t("Mod pictures and pages kept so they load faster. They stay under the window cache limit");
    case "webview-data": return t("Saved settings and files the window needs to run. Clearing the cache leaves them alone");
    case "browser-cache": return t("Character portraits, game icons, creator stats, and recent searches the window keeps. They load again when needed");
    case "other": return t("Other files in gachamod's data folder");
    case "xxmi": return t("The launcher and the loaders of games gachamod doesn't manage");
    default: return undefined;
  }
}

function stepText(s: StorageStep | null): string {
  const game = s?.game ? gameShort(allGames().find((g) => g.id === s.game)) || s.game : "";
  switch (s?.step) {
    case "data": return t("Measuring the trash, downloads, and backups");
    case "loader": return t("Measuring {game} loader folder", { game });
    case "copies": return t("Comparing {game} mods that look alike", { game });
    case "others": return t("Looking for {game} mods in other managers", { game });
    case "xxmi": return t("Measuring XXMI Launcher");
    default: return t("Reading mod sizes");
  }
}

const shortOf = (game: GameId) => gameShort(allGames().find((g) => g.id === game)) || game;
const nameOf = (game: GameId) => gameName(allGames().find((g) => g.id === game)) || game;

const reveal = (p: string | null | undefined) => { if (p) shell.revealPath(p).catch((e) => toast(errorText(e), true)); };

// ── actions ──

// The cleanups running now, by job ("archives:gi", "clear:thumbs:"). Their buttons stay busy until each ends, even
// when a panel draws again, and a second click doesn't start one twice.
let jobs: ReadonlySet<string> = new Set();
const jobSubs = new Set<() => void>();
const setJobs = (next: ReadonlySet<string>) => { jobs = next; jobSubs.forEach((f) => f()); };
const useJobs = () => useSyncExternalStore((f) => { jobSubs.add(f); return () => jobSubs.delete(f); }, () => jobs);
async function job(key: string, run: () => Promise<void>) {
  if (jobs.has(key)) return;
  setJobs(new Set([...jobs, key]));
  try { await run(); } finally { setJobs(new Set([...jobs].filter((k) => k !== key))); }
}
type Job = string | ((running: ReadonlySet<string>) => boolean);
const clearKey = (kind: StorageClearKind, game: GameId | null) => `clear:${kind}:${game ?? ""}`;
/** Moving every game's archives covers each game's, and the other way round. */
const archivesBusy = (game: GameId | null) => (running: ReadonlySet<string>) =>
  running.has("archives:all") || (game ? running.has(`archives:${game}`) : [...running].some((k) => k.startsWith("archives:")));

async function recycleArchives(game: GameId | null) {
  if (archivesBusy(game)(jobs)) return;
  await job(`archives:${game ?? "all"}`, async () => {
    try {
      const b = await storage.recycleArchives(game);
      if (b) toast(t("Moved {size} of archives to the Recycle Bin", { size: formatBytes(b) }));
      else toast(t("No archive to move. Downloads in progress keep theirs"), false, showDownloads());
      patchReport((r) => ({ ...r, games: r.games.map((g) => (game && g.game !== game ? g : { ...g, items: g.items.filter((i) => i.key !== "archives") })) }));
    } catch (e) { toast(errorText(e), true); }
  });
}

async function clearCache(game: GameId) {
  const g = allGames().find((x) => x.id === game);
  if (g?.running) { toast(t("Close the game first")); return; }
  await job(`shader:${game}`, async () => {
    try {
      const b = await dev.clearShaderCache(game);
      toast(b ? t("Freed {size}", { size: formatBytes(b) }) : t("The shader cache is already empty"));
      dropItem(game, "shader-cache");
    } catch (e) { toast(errorText(e), true); }
  });
}

async function clearDumps(game: GameId) {
  await job(`dumps:${game}`, async () => {
    try {
      const b = await dev.clearFrameDumps(game);
      toast(b ? t("Moved {size} of frame dumps to the Recycle Bin", { size: formatBytes(b) }) : t("There are no frame dumps to move"));
      dropItem(game, "frame-dumps");
    } catch (e) { toast(errorText(e), true); }
  });
}

async function purgeOverdue() {
  await job("purge", async () => {
    const viewTrash = { label: t("View trash"), run: () => go({ view: "library", tab: "archive" }) };
    try {
      let n = await library.trashPurge(null);
      // that pass leaves alone files it can't delete; deleting what's still overdue one at a time says why
      const now = Date.now() / 1000;
      const left = (await library.archive(null)).filter((e) => e.trashId !== null && e.filesUntil !== null && e.filesUntil <= now
        && (e.reason !== "replaced" || e.removedAt <= now - 600));
      const failed: Array<{ name: string; error: string; bytes: number }> = [];
      for (const e of left) {
        try { await library.trashPurge(e.trashId); n++; } catch (err) { failed.push({ name: e.name, error: errorText(err), bytes: e.sizeBytes }); }
      }
      if (n) toast(tn(n, "Deleted the files of {n} removed mod. Mods, Trash keeps the record", "Deleted the files of {n} removed mods. Mods, Trash keeps their records"), false, viewTrash);
      if (failed.length) {
        // up to three by name, then a count
        const why = stops([...failed.slice(0, 3).map((f) => t("{name}: {error}", { name: f.name, error: f.error })),
          ...(failed.length > 3 ? [tn(failed.length - 3, "And {n} more", "And {n} more")] : [])]);
        toast(tn(failed.length, "Couldn't delete the files of {n} removed mod. {why}", "Couldn't delete the files of {n} removed mods. {why}", { why }), true, viewTrash);
      }
      if (!n && !failed.length) toast(t("Nothing in the trash was older than the set days"), false,
        { label: t("Trash settings"), run: () => go({ view: "settings", section: "set-trash-days" }) });
      patchReport((r) => ({ ...r, trashOverdue: failed.reduce((s, f) => s + f.bytes, 0) }));
    } catch (e) { toast(errorText(e), true); }
  });
}

function dropItem(game: GameId, key: string) {
  patchReport((r) => ({ ...r, games: r.games.map((g) => (g.game === game ? { ...g, items: g.items.filter((i) => i.key !== key) } : g)) }));
}

/** An item's size after `freed` bytes went (all of it when `all`), in one game's list or the shared one. */
function shrinkItem(game: GameId | null, key: string, freed: number, all: boolean) {
  const less = (items: StorageItem[]) => items
    .map((i) => (i.key !== key ? i : { ...i, bytes: all ? 0 : Math.max(0, i.bytes - freed), count: all ? 0 : i.count }))
    .filter((i) => i.key !== key || i.bytes > 0);
  patchReport((r) => (game
    ? { ...r, games: r.games.map((g) => (g.game === game ? { ...g, items: less(g.items) } : g)) }
    : { ...r, app: less(r.app) }));
}

/** Delete something gachamod can make again, or an unused copy. `all`: the whole row goes (not just part of it). */
async function clearStored(kind: StorageClearKind, game: GameId | null, key: string, all: boolean, none = t("Nothing to clear")) {
  await job(clearKey(kind, game), async () => {
    try {
      const freed = await storage.clear(kind, game);
      if (!freed) { toast(none); return; }
      toast(t("Freed {size}", { size: formatBytes(freed) }));
      shrinkItem(game, key, freed, all);
      // a clear with no game can reach several games' folders, so the sizes are measured again
      if (!game && kind.startsWith("originals")) void measure();
    } catch (e) { toast(errorText(e), true); }
  });
}

/** What No Reload Mod Manager made, kept after a takeover, goes to the Recycle Bin. */
async function recycleNrmm() {
  await job(clearKey("nrmm-trash", null), async () => {
    try {
      const b = await storage.clear("nrmm-trash", null);
      if (!b) { toast(t("Nothing to move")); return; }
      toast(t("Moved {size} to the Recycle Bin", { size: formatBytes(b) }));
      shrinkItem(null, "nrmm-trash", b, true);
    } catch (e) { toast(errorText(e), true); }
  });
}

/** The window's cache is deleted at the next start, since the window holds its files open until then. */
async function clearWindowCache() {
  await job(clearKey("webview", null), async () => {
    try {
      const freed = await storage.clear("webview", null);
      if (!freed) { toast(t("The window has no cache to clear")); return; }
      toast(t("{size} of the window's cache is deleted when gachamod restarts", { size: formatBytes(freed) }), false,
        { label: t("Restart"), run: () => void about.relaunch().catch((e) => toast(errorText(e), true)) });
    } catch (e) { toast(errorText(e), true); }
  });
}

function clearBrowserCache() {
  const freed = clearCaches();
  refreshBrowser();
  toast(freed ? t("Freed {size}", { size: formatBytes(freed) }) : t("Nothing to clear"));
}

/** A cleanup's button. While its job runs it's busy and says what it's doing (`doing`, `doingTitle`). */
function JobButton({ job: which, label, title, doing, doingTitle, onClick, disabled, variant = "ghost" }:
  { job?: Job; label: string; title: string; doing?: string; doingTitle?: string; onClick: () => void; disabled?: boolean; variant?: ButtonVariant }) {
  const running = useJobs();
  const on = !!which && (typeof which === "string" ? running.has(which) : which(running));
  // a clear says how far it is while it's the only one running, since they all report as storage_clear
  const clears = [...running].filter((k) => k.startsWith("clear:"));
  const cleared = useProgress(typeof which === "string" && clears.length === 1 && clears[0] === which ? "storage_clear"
    // emptying the overdue trash: its first pass deletes them all in one call that reports
    : which === "purge" && on ? "trash_purge" : null);
  return <Button size="sm" variant={variant} busy={on} progress={cleared} disabled={disabled} onClick={onClick} title={on ? doingTitle ?? title : title}>{on ? doing ?? label : label}</Button>;
}

/** A Clear that asks first, for copies that can't be made again. */
function ClearAsk({ label, title, heading, what, onYes, job: which, doingTitle, disabled }:
  { label: string; title: string; heading: string; what: string; onYes: () => Promise<void>; job: string; doingTitle: string; disabled?: boolean }) {
  const [ask, setAsk] = useState(false);
  return <>
    <JobButton job={which} label={label} title={title} doing={t("Clearing")} doingTitle={doingTitle} disabled={disabled} onClick={() => setAsk(true)} />
    {ask && <Confirm title={heading} yes={label} danger onYes={onYes} onClose={() => setAsk(false)}><p>{what}</p></Confirm>}
  </>;
}

/** Send copies to the trash (kept at least 10 minutes), with Undo. */
async function removeCopies(groups: StorageDuplicate[]) {
  const byGame = new Map<GameId, string[]>();
  for (const d of groups) byGame.set(d.game, [...(byGame.get(d.game) ?? []), ...d.remove]);
  let gone = new Map<GameId, string[]>();
  const states = new Map<GameId, ModStates | undefined>();
  const send = async () => {
    const next = new Map<GameId, string[]>();
    for (const [game, ids] of byGame) {
      const change = await storage.removeCopies(game, ids);
      publish(game, change);
      if (change.notes.length) toast(change.notes.join(". "), true);
      if (change.removed.length) next.set(game, change.removed);
      states.set(game, change.states?.was);
    }
    gone = next;
  };
  try { await send(); } catch (e) { toast(errorText(e), true); return; }
  const n = [...gone.values()].reduce((s, ids) => s + ids.length, 0);
  if (!n) return;
  const freed = groups.reduce((s, d) => s + d.bytes, 0);
  record({
    label: tn(n, "Moved {n} copy to the trash, {size}", "Moved {n} copies to the trash, {size}", { size: formatBytes(freed) }),
    undo: async () => {
      for (const [game, ids] of gone) {
        const trash = await library.trash(game);
        for (const id of ids) {
          const tr = trash.find((x) => x.modId === id);
          if (tr) publish(game, await library.trashRestore(tr.id));
        }
        // a skin that showed in game shows again
        await putStates(game, states.get(game));
      }
    },
    redo: send,
  });
}

/** Move mods to the trash, a game at a time (each game's toast has Undo). */
async function trashMods(list: StorageMod[]) {
  for (const g of [...new Set(list.map((m) => m.game))]) {
    try {
      const ids = new Set(list.filter((m) => m.game === g).map((m) => m.id));
      const entries = (await library.list(g)).filter((x) => ids.has(x.id));
      if (!entries.length) { toast(t("That mod isn't in the library anymore. Rescan to refresh the list"), true); continue; }
      await removeMods(g, entries);
    } catch (e) { toast(errorText(e), true); }
  }
}

const openMod = (m: { game: GameId; id: string }) => goIn(m.game, { view: "library", modId: m.id });

// ── suggestions ──

const MB = 1024 * 1024;
const GB = 1024 * MB;
const TIPS_KEY = "gm.storage.tips";

/** Dismissed suggestions with the amount they named, so one comes back only when that amount has doubled. */
function readDismissed(): Record<string, number> {
  try { return JSON.parse(localStorage.getItem(TIPS_KEY) ?? "{}") as Record<string, number>; } catch { return {}; }
}

interface Tip { id: string; bytes: number; text: string; action?: { label: string; title: string; run: () => void; job?: Job; doing?: string; doingTitle?: string }; more?: { label: string; title: string; run: () => void } }

function tipsFor(r: StorageReport): Tip[] {
  if (!r.complete) return [];
  const out: Tip[] = [];
  const games = liveGames(r);
  const sum = (key: string) => games.reduce((s, g) => s + (g.items.find((i) => i.key === key)?.bytes ?? 0), 0);
  const archives = sum("archives");
  if (archives >= 500 * MB) {
    out.push({
      id: "archives", bytes: archives,
      text: t("Downloaded archives take {size}. The mods are installed, so they're only needed to install again without downloading.", { size: formatBytes(archives) }),
      action: { label: t("Move to Recycle Bin"), title: t("Moves the kept archives to the Recycle Bin. Downloads in progress keep theirs"), run: () => void recycleArchives(null),
        job: archivesBusy(null), doing: t("Moving"), doingTitle: t("Moving the archives to the Recycle Bin") },
      more: r.keepArchives ? { label: t("Archive setting"), title: t("Opens Settings, Downloads: Delete downloaded archives"), run: () => go({ view: "settings", section: "set-archives" }) } : undefined,
    });
  }
  if (r.trashOverdue >= 50 * MB) {
    out.push({
      id: "trash", bytes: r.trashOverdue,
      text: t("{size} in the trash is past the days you set and wasn't deleted.", { size: formatBytes(r.trashOverdue) }),
      action: { label: t("Delete now"), title: t("Deletes those files as your trash setting says. Mods, Trash keeps each mod's record and GameBanana link"), run: () => void purgeOverdue(),
        job: "purge", doing: t("Deleting"), doingTitle: t("Deleting the trash files past the set days") },
      more: { label: t("Trash settings"), title: t("Opens Settings, Mods: Trash and removed mods"), run: () => go({ view: "settings", section: "storage" }) },
    });
  }
  for (const g of games) {
    const get = (key: string) => g.items.find((i) => i.key === key);
    const name = nameOf(g.game);
    const cache = get("shader-cache");
    // clearing waits for the game to close, so the tip does too
    if (cache && cache.bytes >= GB && !allGames().find((x) => x.id === g.game)?.running) {
      out.push({ id: `cache:${g.game}`, bytes: cache.bytes, text: t("{game} shader cache is {size}. It rebuilds on the next start, which then takes a little longer.", { game: name, size: formatBytes(cache.bytes) }),
        action: { label: t("Clear"), title: t("Deletes the shader cache. The game rebuilds it on the next start"), run: () => void clearCache(g.game),
          job: `shader:${g.game}`, doing: t("Clearing"), doingTitle: t("Deleting the shader cache") } });
    }
    const dumps = get("frame-dumps");
    if (dumps && dumps.bytes >= 200 * MB) {
      out.push({ id: `dumps:${g.game}`, bytes: dumps.bytes, text: t("Frame dumps in the {game} loader folder take {size}. They're only needed while making a mod.", { game: name, size: formatBytes(dumps.bytes) }),
        action: { label: t("Move to Recycle Bin"), title: t("Moves the FrameAnalysis folders to the Recycle Bin"), run: () => void clearDumps(g.game),
          job: `dumps:${g.game}`, doing: t("Moving"), doingTitle: t("Moving the frame dumps to the Recycle Bin") } });
    }
    const log = get("log");
    if (log && log.bytes >= 100 * MB) {
      out.push({ id: `log:${g.game}`, bytes: log.bytes, text: t("The {game} 3DMigoto log is {size}. A high log level writes this much, and the log only helps while making mods.", { game: name, size: formatBytes(log.bytes) }),
        action: { label: t("Log settings"), title: t("Opens Settings, Mod maker switches, where the log level is"), run: () => goIn(g.game, { view: "settings", section: "migoto" }) } });
    }
    for (const o of g.items.filter((i) => i.key === "others" && i.bytes >= 500 * MB)) {
      out.push({ id: `others:${g.game}:${o.name ?? ""}`, bytes: o.bytes,
        text: t("{manager} still keeps {size} of {game} mods outside the Mods folder. gachamod doesn't list them.", { manager: o.name ?? t("Another mod manager"), size: formatBytes(o.bytes), game: name }),
        action: { label: t("Move them in"), title: t("Opens Settings › Mods › Mods from other managers"), run: () => goIn(g.game, { view: "settings", section: "others" }) } });
    }
  }
  return out;
}

function CacheLimitRow() {
  const v = cacheLimitPref.use();
  const change = async (next: CacheLimit) => {
    try { await cacheLimitPref.set(next); } catch (e) { toast(errorText(e), true); return; }
    // over the new limit: the next start trims it, and the toast says how much that frees
    const freed = await storage.clear("webview-trim", null).catch(() => 0);
    toast(freed ? t("The new limit counts from the next start, which frees {size}", { size: formatBytes(freed) }) : t("The new limit counts from the next start"), false,
      { label: t("Restart"), run: () => void about.relaunch().catch((e) => toast(errorText(e), true)) });
  };
  const options = CACHE_LIMITS.map((x) => ({ value: x, label: x === "auto" ? t("Automatic") : formatBytes(Number(x) * 1024 * 1024) }));
  return (
    <SetRow id="set-window-cache" label={t("Window cache limit")}
      tip={t("Mod pictures you've seen are kept on disk so they load faster. Past the limit, the oldest go first. A smaller limit means more pictures download again")}>
      <Select value={v} options={options} onChange={(x) => void change(x)} title={t("Window cache limit")} />
    </SetRow>
  );
}

/** The automatic cleanups: pictures gachamod can make again when they haven't been used for a long time, and the
 *  window cache limit. On the Storage page under Advanced settings. */
export function CachesPanel() {
  const on = trimPref.use();
  return (
    <Panel title={t("Picture and window caches")} icon="image" id="disk-cache">
      <div className="set-rows">
        <SetRow id="set-cache-trim" label={t("Delete old pictures at start")}
          tip={t("Thumbnails older than 60 days and .gmod previews older than 30. They're made again when needed")}>
          <Toggle checked={on} onChange={(v) => void trimPref.set(v, v ? t("Deleting old pictures at start") : t("Keeping old pictures"))} />
        </SetRow>
        <CacheLimitRow />
      </div>
    </Panel>
  );
}

function Tips({ report }: { report: StorageReport }) {
  const [dismissed, setDismissed] = useState(readDismissed);
  const all = tipsFor(report);
  const isHidden = (tip: Tip) => !!dismissed[tip.id] && tip.bytes < dismissed[tip.id]! * 2;
  const tips = all.filter((tip) => !isHidden(tip));
  const hidden = all.filter(isHidden);
  const save = (next: Record<string, number>) => {
    setDismissed(next);
    try { localStorage.setItem(TIPS_KEY, JSON.stringify(next)); } catch { /* storage unavailable */ }
  };
  const hide = (tip: Tip) => save({ ...dismissed, [tip.id]: tip.bytes });
  const restore = () => {
    const next = { ...dismissed };
    for (const tip of hidden) delete next[tip.id];
    save(next);
  };
  if (!tips.length && !hidden.length) return null;
  return <>
    {tips.length > 0 && <ul className="st-tips" aria-label={t("Cleaning suggestions")}>
      {tips.map((tip) => (
        <li key={tip.id} className="st-tip">
          <span className="st-tip-t">{tip.text}</span>
          {tip.action && <JobButton variant="secondary" job={tip.action.job} label={tip.action.label} title={tip.action.title} doing={tip.action.doing}
            doingTitle={tip.action.doingTitle} onClick={tip.action.run} />}
          {tip.more && <Button size="sm" variant="ghost" onClick={tip.more.run} title={tip.more.title}>{tip.more.label}</Button>}
          <IconButton size="sm" icon="x" label={t("Hide this suggestion")} onClick={() => hide(tip)} />
        </li>
      ))}
    </ul>}
    {hidden.length > 0 && <Button size="sm" variant="ghost" className="st-more st-restore" onClick={restore}
      title={t("Brings back the cleaning suggestions you hid")}>{tn(hidden.length, "Show {n} hidden suggestion", "Show {n} hidden suggestions")}</Button>}
  </>;
}

// ── the overview ──

type View = "category" | "game" | "character";
let lastView: View = "category";

function Bar({ value, max }: { value: number; max: number }) {
  return <span className="st-bar" aria-hidden="true"><span style={{ width: `${max ? Math.max(1, (value / max) * 100) : 0}%` }} /></span>;
}

/** The actions a single item offers, beside "Show in Explorer". */
function ItemActions({ game, item }: { game: GameId | null; item: StorageItem }) {
  const running = !!game && !!allGames().find((g) => g.id === game)?.running;
  const jobsNow = useJobs();
  /** A Clear for something gachamod can make again. */
  const clear = (kind: StorageClearKind, g: GameId | null, all: boolean, title: string, doingTitle: string, none?: string, label = t("Clear"), disabled?: boolean) => (
    <JobButton job={clearKey(kind, g)} label={label} title={title} doing={t("Clearing")} doingTitle={doingTitle} disabled={disabled}
      onClick={() => void clearStored(kind, g, item.key, all, none)} />
  );
  switch (item.key) {
    case "trash": return <>
      {game && <Button size="sm" variant="ghost" onClick={() => goIn(game, { view: "library", tab: "archive" })} title={t("Opens Mods > Trash")}>{t("View trash")}</Button>}
      <Button size="sm" variant="ghost" onClick={() => go({ view: "settings", section: "storage" })} title={t("Opens Settings, Mods: Trash and removed mods")}>{t("Trash settings")}</Button>
    </>;
    case "archives": return <JobButton job={archivesBusy(game)} label={t("Move to Recycle Bin")} title={t("Moves the kept archives to the Recycle Bin. Downloads in progress keep theirs")}
      doing={t("Moving")} doingTitle={t("Moving the archives to the Recycle Bin")} onClick={() => void recycleArchives(game)} />;
    case "parts": return <Button size="sm" variant="ghost" onClick={() => go("downloads")} title={t("Opens Downloads, where Retry picks them up")}>{t("Downloads")}</Button>;
    case "backups": return <Button size="sm" variant="ghost" onClick={() => go({ view: "settings", section: "disk-backups" })} title={t("Shows each backup: what it is, when it was made, and the size")}>{t("View backups")}</Button>;
    case "shader-cache": return game ? <JobButton job={`shader:${game}`} label={t("Clear")} disabled={running} onClick={() => void clearCache(game)}
      title={running ? t("Close the game first") : t("Deletes the shader cache. The game rebuilds it on the next start")} doing={t("Clearing")} doingTitle={t("Deleting the shader cache")} /> : null;
    case "frame-dumps": return game ? <JobButton job={`dumps:${game}`} label={t("Move to Recycle Bin")} title={t("Moves the FrameAnalysis folders to the Recycle Bin")}
      doing={t("Moving")} doingTitle={t("Moving the frame dumps to the Recycle Bin")} onClick={() => void clearDumps(game)} /> : null;
    case "log": return game ? <>
      {clear("log", game, true, running ? t("Close the game first") : t("Deletes the log. The game starts a new one"), t("Deleting the log"), undefined, t("Clear"), running)}
      <Button size="sm" variant="ghost" onClick={() => goIn(game, { view: "settings", section: "migoto" })} title={t("Opens Settings, Mod maker switches, where the log level is")}>{t("Log settings")}</Button>
    </> : null;
    case "live-menu": return game ? <Button size="sm" variant="ghost" onClick={() => goIn(game, { view: "settings", section: "ingame" })} title={t("Opens Switch skins in game")}>{t("Switch skins in game")}</Button> : null;
    case "originals": return <>
      {clear("originals-gone", game, false, t("Deletes the copies of mods that are no longer installed or in the trash"), t("Deleting the copies of mods that are gone"),
        t("No removed mod has copies here"), t("Clear unused"), jobsNow.has(clearKey("originals", game)))}
      {game && <ClearAsk label={t("Clear all")} title={t("Deletes every original copy, after asking")} heading={t("Delete the original mod files?")}
        what={t("Put back original files can't bring the author's version back for these mods afterwards. A copy is kept again the next time gachamod changes a file.")}
        job={clearKey("originals", game)} doingTitle={t("Deleting every original copy")} disabled={jobsNow.has(clearKey("originals-gone", game))}
        onYes={() => clearStored("originals", game, "originals", true)} />}
    </>;
    case "thumbs": return clear("thumbs", null, true, t("Deletes the thumbnails. They're made again when a mod shows"), t("Deleting the thumbnails"));
    case "cache": return clear("cache", null, true, t("Deletes the pictures taken out of .gmod files. They're taken out again when a file is opened"), t("Deleting the pictures taken out of .gmod files"));
    case "staging": return clear("staging", null, false, t("Deletes files left from unpacking downloads. Installs in progress keep theirs"), t("Deleting the files left from unpacking"),
      t("Nothing to clear. Installs in progress keep their files"));
    case "icons": return clear("icons", null, true, t("Deletes the saved game icons. They're taken from the games again when needed. Desktop quickstart shortcuts keep their icons"), t("Deleting the saved game icons"));
    case "media": return clear("media-unused", null, false, t("Deletes the pictures no profile uses"), t("Deleting the pictures no profile uses"), t("Every picture here is used by a profile"), t("Clear unused"));
    case "extensions":
    case "extensions-trash": return <Button size="sm" variant="ghost" onClick={() => go({ view: "extensions" })} title={t("Opens Extensions")}>{t("View extensions")}</Button>;
    case "database": return <Button size="sm" variant="ghost" onClick={() => go({ view: "settings", section: "disk-backups" })} title={t("Shows the daily copies of the database, with the size of each")}>{t("View backups")}</Button>;
    case "logs": return <>
      {clear("logs-old", null, false, t("Deletes the old log, crash files already sent, and rendering incident files. The logs in use stay"), t("Deleting the old logs"),
        t("No old logs to clear. The logs in use stay"), t("Clear old"))}
      <Button size="sm" variant="ghost" onClick={() => go({ view: "settings", section: "logs" })} title={t("Opens Settings, Feedback and privacy: Log files")}>{t("Log settings")}</Button>
    </>;
    case "fixers": return <Button size="sm" variant="ghost" onClick={() => openProblems("fixers")} title={t("Opens the fixers in Mods › Problems")}>{t("Open fixers")}</Button>;
    case "ai": return <Button size="sm" variant="ghost" onClick={() => go({ view: "settings", section: "set-ai-key" })} title={t("Opens Settings, AI helper: API keys")}>{t("AI helper settings")}</Button>;
    case "login": return <Button size="sm" variant="ghost" onClick={() => go({ view: "settings", section: "account" })} title={t("Opens Settings, GameBanana: signing out deletes the sign-in")}>{t("GameBanana settings")}</Button>;
    case "setup": return clear("setup", null, false, t("Deletes files left by an XXMI Launcher install that stopped part way"), t("Deleting the files the XXMI Launcher install left"),
      t("Nothing to clear. An install in progress keeps the files"));
    case "nrmm-trash": return <JobButton job={clearKey("nrmm-trash", null)} label={t("Move to Recycle Bin")} title={t("Moves the leftovers to the Recycle Bin, where Windows can still put them back")}
      doing={t("Moving")} doingTitle={t("Moving the leftovers to the Recycle Bin")} onClick={() => void recycleNrmm()} />;
    case "xxmi": return <Button size="sm" variant="ghost" onClick={() => go({ view: "settings", section: "xxmi" })} title={t("Opens Settings, Games: XXMI Launcher, where it can be uninstalled")}>{t("XXMI Launcher settings")}</Button>;
    case "extension-data": return <>
      <Button size="sm" variant="ghost" onClick={() => go({ view: "extensions" })} title={t("Opens Extensions")}>{t("View extensions")}</Button>
      {clear("extension-data-gone", null, false, t("Deletes the saved data of extensions that are no longer installed"), t("Deleting the saved data of removed extensions"),
        t("No removed extension has saved data"), t("Clear unused"), jobsNow.has(clearKey("extension-data", null)))}
      <ClearAsk label={t("Clear all")} title={t("Deletes what every extension saved, after asking")} heading={t("Delete what extensions saved?")}
        what={t("Extensions lose their saved settings and start fresh.")} job={clearKey("extension-data", null)} doingTitle={t("Deleting what every extension saved")}
        disabled={jobsNow.has(clearKey("extension-data-gone", null))} onYes={() => clearStored("extension-data", null, "extension-data", true)} />
    </>;
    case "archive": return <Button size="sm" variant="ghost" onClick={() => go({ view: "library", tab: "archive" })} title={t("Opens Mods > Trash")}>{t("View trash")}</Button>;
    case "webview": return <>
      <JobButton job={clearKey("webview", null)} label={t("Clear")} title={t("Deletes the window's cached pictures and pages the next time gachamod starts. Saved settings stay")}
        doing={t("Clearing")} doingTitle={t("Measuring the window's cache")} onClick={() => void clearWindowCache()} />
      <Button size="sm" variant="ghost" onClick={() => go({ view: "settings", section: "set-window-cache" })} title={t("Goes to the window cache limit")}>{t("Set limit")}</Button>
    </>;
    case "browser-cache": return <Button size="sm" variant="ghost" onClick={clearBrowserCache} title={t("Deletes the saved portraits, icons, creator stats, and recent searches. They load again when needed")}>{t("Clear")}</Button>;
    case "others": return game ? <Button size="sm" variant="ghost" onClick={() => goIn(game, { view: "settings", section: "others" })} title={t("Opens Settings › Mods › Mods from other managers")}>{t("Move them in")}</Button> : null;
    default: return null;
  }
}

function countText(i: StorageItem): string {
  if (!i.count) return "";
  if (i.key === "mods-on" || i.key === "mods-off" || i.key === "trash" || i.key === "others") return tn(i.count, "{n} mod", "{n} mods");
  if (i.key === "backups") return tn(i.count, "{n} backup", "{n} backups");
  return tn(i.count, "{n} file", "{n} files");
}

function ItemRow({ game, item, showGame }: { game: GameId | null; item: StorageItem; showGame: boolean }) {
  const tip = itemTip(item, game);
  const meta = [showGame && game ? shortOf(game) : "", countText(item)].filter(Boolean).join(" · ");
  return (
    <li className="st-item">
      <span className="st-item-t" title={tip}><b>{itemLabel(item)}</b>{meta && <span className="hint">{meta}</span>}<FolderLine path={item.path} /></span>
      <span className="st-size">{formatBytes(item.bytes)}</span>
      <span className="st-acts">
        <ItemActions game={game} item={item} />
        {item.path && <IconButton size="sm" icon="folder" label={t("Show in Explorer")} onClick={() => reveal(item.path)} />}
      </span>
    </li>
  );
}

/** The words a search over the overview looks through for one item. */
const itemWords = (game: GameId | null, item: StorageItem) =>
  [itemLabel(item), itemTip(item, game), categoryLabel(item.category), item.name, item.path, game ? nameOf(game) : null, game ? shortOf(game) : null];

/** What the total says under it: when it was measured, or that the rest is measured in the background. A paused or
 *  stopped measure says when it carries on, never that something wasn't measured. */
function totalHint(report: StorageReport, measuring: boolean): string {
  if (measuring) return report.complete ? t("Measured {when}. Measuring again in the background", { when: timeAgo(report.measuredAt) }) : t("Mod sizes so far. The rest is being measured in the background");
  if (report.complete) return t("Measured {when}", { when: timeAgo(report.measuredAt) });
  return paused ? t("Mod sizes so far. The rest is measured the next time you open Storage") : t("Mod sizes so far. The rest is measured in the background");
}

export function StoragePanel({ onPage }: { onPage?: boolean }) {
  const { report, measuring, step } = useReport(onPage);
  const sc = useScope();
  const games = useGames();
  const [view, setViewState] = useState<View>(lastView);
  const setView = (v: View) => { lastView = v; setViewState(v); };
  const [open, setOpen] = useState<StorageCategory | null>(null);
  const [allChars, setAllChars] = useState(false);
  const ls = useListState("storage.overview", { sort: "size-desc", f: { size: "any" as SizePick } });
  const words = searchWords(ls.q);
  const fits = (bytes: number, ...texts: Array<string | null | undefined>) => sizeFits(bytes, ls.f.size) && matchesSearch(words, ...texts);

  const browser = useBrowserBytes();
  const live = useMemo(() => (report ? liveGames(report) : []), [report]);
  const inScope = sc === "all" ? live : live.filter((g) => g.game === sc);
  // the window's saved page data isn't a folder, so the report doesn't have it
  const appItems = useMemo<StorageItem[]>(() => [...(report?.app ?? []),
    ...(report && browser > 0 ? [{ key: "browser-cache", category: "app" as const, bytes: browser, count: cacheCount(), path: null, name: null }] : [])], [report, browser]);
  const app = sc === "all" ? appItems : [];
  const total = inScope.reduce((s, g) => s + g.bytes, 0) + app.reduce((s, i) => s + i.bytes, 0);

  const cats = useMemo(() => {
    const rows = CATEGORIES.map((c) => ({ c, items: [] as Array<{ game: GameId | null; item: StorageItem }>, bytes: 0 }));
    for (const g of inScope) for (const item of g.items) rows.find((r) => r.c === item.category)?.items.push({ game: g.game, item });
    for (const item of app) rows.find((r) => r.c === item.category)?.items.push({ game: null, item });
    for (const r of rows) r.bytes = r.items.reduce((s, x) => s + x.item.bytes, 0);
    return rows.filter((r) => r.bytes > 0);
  }, [inScope, app]);
  // a search or a size shows the items that fit, under their categories, open
  const narrowed = !!words.length || ls.f.size !== "any";
  const shownCats = sortList(cats.map((r) => ({ ...r, items: sortList(r.items.filter((x) => fits(x.item.bytes, ...itemWords(x.game, x.item))), ls.sort,
    { size: (x) => x.item.bytes, name: (x) => itemLabel(x.item) }) })).filter((r) => !narrowed || r.items.length),
    ls.sort, { size: (r) => r.bytes, name: (r) => categoryLabel(r.c) });

  const chars = useMemo(() => {
    const by = new Map<string, { game: GameId; name: string | null; bytes: number; mods: number }>();
    for (const m of report?.mods ?? []) {
      if (sc !== "all" && m.game !== sc) continue;
      const name = m.character?.trim() || null;
      const k = `${m.game}\u0000${name ?? ""}`;
      const c = by.get(k) ?? { game: m.game, name, bytes: 0, mods: 0 };
      c.bytes += m.bytes; c.mods++;
      by.set(k, c);
    }
    return [...by.values()];
  }, [report, sc]);
  const shownChars = sortList(chars.filter((c) => fits(c.bytes, c.name ?? t("No character"), nameOf(c.game), shortOf(c.game))), ls.sort,
    { size: (c) => c.bytes, name: (c) => c.name ?? "" });
  const maxChar = Math.max(0, ...chars.map((c) => c.bytes));

  const scopes = [{ value: "all", label: t("All games") }, ...live.map((g) => ({ value: g.game, label: gameName(games.find((x) => x.id === g.game)) || g.game }))];
  const appBytes = appItems.reduce((s, i) => s + i.bytes, 0);
  const shownGames = sortList(live.filter((g) => fits(g.bytes, nameOf(g.game), shortOf(g.game))), ls.sort, { size: (g) => g.bytes, name: (g) => nameOf(g.game) });
  const showShared = appBytes > 0 && fits(appBytes, t("Shared by all games"));
  const nothing = <p className="hint">{t("Nothing matches. Clear filters shows everything again.")}</p>;

  return (
    <Panel title={t("Disk space")} icon="box" id="disk"
      actions={<Button size="sm" variant="ghost" icon="refresh" busy={measuring} onClick={() => void measure()} title={t("Measure every folder again")}>{t("Measure again")}</Button>}>
      {!report
        ? <NoReport />
        : <>
          <div className="st-head">
            <div className="st-total"><b>{formatBytes(total)}</b>
              <span className="hint">{totalHint(report, measuring)}</span>
            </div>
            <span className="st-pick">
              {scopes.length > 2 && <Select value={sc} onChange={(v) => setScope(v)} options={scopes} title={t("Which games to count")} />}
              <Segmented value={view} onChange={setView} label={t("Break down by")} size="sm" options={[
                { value: "category", label: t("Category"), title: t("Mods, the trash, downloads, backups, loaders, and gachamod data") },
                { value: "game", label: t("Game"), title: t("Each game with everything that belongs to it") },
                { value: "character", label: t("Character"), title: t("Each character's mods") },
              ]} />
            </span>
          </div>
          {measuring && <MeasureLine step={step} />}
          {!measuring && !report.complete && (
            <p className="hint row st-later"><span>{t("Copies are compared and the other folders measured when the rest is measured.")}</span>
              <Button size="sm" icon="refresh" onClick={() => void measure()} title={t("Measures every folder now, in the background")}>{t("Measure now")}</Button></p>
          )}
          <Tips report={report} />
          <ListBar q={ls.q} onQ={ls.setQ} placeholder={view === "character" ? t("Search characters") : t("Search what takes space")}
            filters={[{ value: ls.f.size, options: sizeOptions(), onChange: (v) => ls.setF("size", v as SizePick), title: t("Size") }]}
            sort={ls.sort} sorts={sortOptions(["size", "name"])} onSort={ls.setSort} filtered={ls.filtered} onClear={ls.clear} />

          {view === "category" && (shownCats.length ? (
            <ul className="st-rows">
              {shownCats.map((r) => {
                const isOpen = narrowed || open === r.c;
                return (
                  <li key={r.c} className="st-row">
                    <button type="button" className="st-row-b" aria-expanded={isOpen} onClick={() => setOpen(open === r.c ? null : r.c)} title={categoryTip(r.c)}>
                      <span className="st-row-t">{categoryLabel(r.c)}{narrowed && <span className="hint">{tn(r.items.length, "{n} match", "{n} matches")}</span>}</span>
                      <Bar value={r.bytes} max={Math.max(...cats.map((x) => x.bytes))} />
                      <span className="st-size">{formatBytes(r.bytes)}</span>
                    </button>
                    {isOpen && <ul className="st-items">{r.items.map((x, i) => <ItemRow key={`${x.game ?? ""}:${x.item.key}:${x.item.name ?? ""}:${i}`} game={x.game} item={x.item} showGame={sc === "all"} />)}</ul>}
                  </li>
                );
              })}
            </ul>
          ) : nothing)}

          {view === "game" && (shownGames.length || showShared ? (
            <ul className="st-rows">
              {shownGames.map((g) => (
                <li key={g.game} className="st-row">
                  <button type="button" className="st-row-b" onClick={() => { setScope(g.game); setView("category"); }} title={t("Show what {game} uses, by category", { game: nameOf(g.game) })}>
                    <span className="st-row-t">{nameOf(g.game)}</span>
                    <Bar value={g.bytes} max={Math.max(...live.map((x) => x.bytes), appBytes)} />
                    <span className="st-size">{formatBytes(g.bytes)}</span>
                  </button>
                </li>
              ))}
              {showShared && (
                <li className="st-row">
                  <button type="button" className="st-row-b" onClick={() => { setScope("all"); setView("category"); setOpen("app"); }} title={t("XXMI Launcher and gachamod data, which no single game owns")}>
                    <span className="st-row-t">{t("Shared by all games")}</span>
                    <Bar value={appBytes} max={Math.max(...live.map((x) => x.bytes), appBytes)} />
                    <span className="st-size">{formatBytes(appBytes)}</span>
                  </button>
                </li>
              )}
            </ul>
          ) : nothing)}

          {view === "character" && (
            !chars.length ? <p className="hint">{t("No mods yet.")}</p> : !shownChars.length ? nothing : <>
              <ul className="st-rows">
                {(allChars ? shownChars : shownChars.slice(0, 15)).map((c) => (
                  <li key={`${c.game}:${c.name ?? ""}`} className="st-row">
                    <button type="button" className="st-row-b" onClick={() => goIn(c.game, c.name ? { view: "library", character: c.name } : { view: "library" })}
                      title={c.name ? t("Show {name}'s mods", { name: c.name }) : t("Show the mods")}>
                      <span className="st-row-t">{c.name ?? t("No character")}<span className="hint">{[sc === "all" ? shortOf(c.game) : "", tn(c.mods, "{n} mod", "{n} mods")].filter(Boolean).join(" · ")}</span></span>
                      <Bar value={c.bytes} max={maxChar} />
                      <span className="st-size">{formatBytes(c.bytes)}</span>
                    </button>
                  </li>
                ))}
              </ul>
              {shownChars.length > 15 && <Button size="sm" variant="ghost" className="st-more" onClick={() => setAllChars(!allChars)}>{allChars ? t("Show fewer") : tn(shownChars.length - 15, "Show {n} more", "Show {n} more")}</Button>}
            </>
          )}
        </>}
    </Panel>
  );
}

// ── the biggest mods ──

/** What a panel shows before the first measure is back: the wait, or why the mods couldn't be read with Try again.
 *  The first pass reads the library from the database, so there's nothing measured yet to skip to. */
function NoReport() {
  const { step, measuring, error } = useStorage();
  if (error && !measuring) {
    return <p className="hint row"><span>{t("Couldn't read the mod sizes: {error}", { error })}</span>
      <Button size="sm" icon="refresh" onClick={() => void measure()} title={t("Measure every folder again")}>{t("Try again")}</Button></p>;
  }
  return <Waiting what={stepText(step)} hold={HOLD.db} />;
}

/** A panel shown before the first measure is back, so one drawn alone in search results isn't blank. */
function Measuring({ title, icon, id }: { title: string; icon: "sort" | "layers"; id: string }) {
  return <Panel title={title} icon={icon} id={id}><NoReport /></Panel>;
}

const sizeMeta = (bytes: number, files?: number) => (
  <><span className="st-size">{formatBytes(bytes)}</span>{!!files && <span>{tn(files, "{n} file", "{n} files")}</span>}</>
);

/** The game filter of a list, from the games in it. Left out when the page's game picker already narrows it to one. */
const gameFilter = (ids: GameId[], value: string, onChange: (v: string) => void) => ({
  value, onChange, title: t("Game"),
  options: [{ value: "all", label: t("All games") }, ...[...new Set(ids)].map((g) => ({ value: g, label: nameOf(g) }))],
});

type ModState = "all" | "on" | "off";

export function BiggestModsPanel({ onPage }: { onPage?: boolean }) {
  // what the delete buttons say follows these two settings
  useTrashDays();
  useUnsourced();
  const { report } = useReport(onPage);
  const sc = useScope();
  const adult = useAdult();
  const ls = useListState("storage.biggest", { sort: "size-desc", f: { state: "all" as ModState, game: "all", size: "any" as SizePick, age: "any" as AgePick } });
  const [view, setView] = useListView("storage.biggest");
  const [picked, setPicked] = useState<Set<string>>(new Set());
  if (!report) return <Measuring title={t("Biggest mods")} icon="sort" id="disk-big" />;
  const game = sc !== "all" ? sc : ls.f.game;
  const mine = report.mods.filter((m) => game === "all" || m.game === game);
  const words = searchWords(ls.q);
  const found = sortList(mine.filter((m) => (ls.f.state === "all" || m.enabled === (ls.f.state === "on")) && sizeFits(m.bytes, ls.f.size)
    && ageFits(m.installedAt, ls.f.age) && matchesSearch(words, m.name, m.character, nameOf(m.game), shortOf(m.game), m.path)),
    ls.sort, { size: (m) => m.bytes, date: (m) => m.installedAt, name: (m) => m.name });
  const sel = found.filter((m) => picked.has(`${m.game}:${m.id}`));
  const items: ThumbItem[] = found.map((m) => ({
    key: `${m.game}:${m.id}`,
    title: m.name,
    sub: <>{[m.character ?? t("No character"), sc === "all" ? shortOf(m.game) : ""].filter(Boolean).join(" · ")}<FolderLine path={m.path} /></>,
    meta: <>{sizeMeta(m.bytes, m.files)}<span title={new Date(m.installedAt * 1000).toLocaleString()}><Icon name="clock" />{t("Added {when}", { when: timeAgo(m.installedAt) })}</span></>,
    picture: pictureOf(m, adult),
    badge: m.enabled ? undefined : <Badge>{t("Off")}</Badge>,
    off: !m.enabled,
    open: () => openMod(m),
    tip: t("{mod}. Enter opens it in Mods, arrow keys move between mods", { mod: m.name }),
    actions: <>
      <IconButton size="sm" icon="folder" label={t("Show in Explorer")} onClick={() => reveal(m.path)} />
      <IconButton size="sm" icon="trash" label={removeWords().label} title={removeWords().title} onClick={() => void trashMods([m])} />
    </>,
  }));
  return (
    <Panel title={t("Biggest mods")} icon="sort" id="disk-big" count={found.length || undefined} actions={<ViewSwitch value={view} onChange={setView} />}>
      {mine.length > 0 && <ListBar q={ls.q} onQ={ls.setQ} placeholder={t("Search mods, characters, or folders")} sort={ls.sort} onSort={ls.setSort}
        sorts={sortOptions(["size", "date", "name"])} filtered={ls.filtered} onClear={ls.clear} filters={[
          sc === "all" && gameFilter(report.mods.map((m) => m.game), ls.f.game, (v) => ls.setF("game", v)),
          { value: ls.f.state, onChange: (v) => ls.setF("state", v as ModState), title: t("On or off"), options: [
            { value: "all", label: t("On and off") }, { value: "on", label: t("Only on") }, { value: "off", label: t("Only off") }] },
          { value: ls.f.size, options: sizeOptions(), onChange: (v) => ls.setF("size", v as SizePick), title: t("Size") },
          { value: ls.f.age, options: ageOptions(), onChange: (v) => ls.setF("age", v as AgePick), title: t("Added") },
        ]} />}
      {!mine.length
        ? <p className="hint">{t("No mods yet.")}</p>
        : !items.length
          ? <p className="hint">{t("No mod matches. Clear filters shows them all again.")}</p>
          : <ThumbList items={items} view={view} label={t("Biggest mods")} page={10} reset={`${game}:${ls.key}`} min="12rem" selected={picked} onSelect={setPicked} />}
      <SelectionBar count={sel.length} onClear={() => setPicked(new Set())}>
        <Button size="sm" variant="danger" icon="trash" onClick={() => { setPicked(new Set()); void trashMods(sel); }}
          title={removeWords().title}>{removeWords().label}</Button>
      </SelectionBar>
    </Panel>
  );
}

// ── mods installed twice ──

type DupKind = "all" | "same" | "download";

export function DuplicatesPanel({ onPage }: { onPage?: boolean }) {
  const { report, measuring } = useReport(onPage);
  const sc = useScope();
  const adult = useAdult();
  const [busy, setBusy] = useState<string | null>(null);
  const ls = useListState("storage.copies", { sort: "size-desc", f: { kind: "all" as DupKind, game: "all", size: "any" as SizePick } });
  const [view, setView] = useListView("storage.copies");
  if (!report) return <Measuring title={t("Mods installed twice")} icon="layers" id="disk-dupes" />;
  const mods = new Map(report.mods.map((m) => [m.id, m]));
  const game = sc !== "all" ? sc : ls.f.game;
  const all = report.duplicates.filter((d) => (game === "all" || d.game === game) && mods.has(d.keep) && d.remove.some((id) => mods.has(id)))
    .map((d) => ({ ...d, remove: d.remove.filter((id) => mods.has(id)) }));
  const words = searchWords(ls.q);
  const newest = (d: StorageDuplicate) => Math.max(...[d.keep, ...d.remove].map((id) => mods.get(id)!.installedAt));
  const groups = sortList(all.filter((d) => (ls.f.kind === "all" || d.kind === ls.f.kind) && sizeFits(d.bytes, ls.f.size)
    && [d.keep, ...d.remove].some((id) => { const m = mods.get(id)!; return matchesSearch(words, m.name, m.character, nameOf(m.game), m.path); })),
    ls.sort, { size: (d) => d.bytes, date: newest, name: (d) => mods.get(d.keep)!.name });
  const copies = (d: StorageDuplicate): ThumbItem[] => [d.keep, ...d.remove].map((id) => {
    const m = mods.get(id)!;
    return {
      key: id,
      title: m.name,
      sub: <>{[m.character ?? "", m.enabled ? t("On") : t("Off"), t("added {when}", { when: timeAgo(m.installedAt) })].filter(Boolean).join(" · ")}<FolderLine path={m.path} /></>,
      meta: sizeMeta(m.bytes, m.files),
      picture: pictureOf(m, adult),
      badge: id === d.keep ? <Badge tone="ok">{t("Stays")}</Badge> : <Badge>{t("Goes to trash")}</Badge>,
      off: !m.enabled,
      open: () => openMod(m),
      tip: t("{mod}. Enter opens it in Mods, arrow keys move between mods", { mod: m.name }),
      actions: <IconButton size="sm" icon="folder" label={t("Show in Explorer")} onClick={() => reveal(m.path)} />,
    };
  });
  const same = groups.filter((d) => d.kind === "same");
  const run = async (key: string, list: StorageDuplicate[]) => { setBusy(key); try { await removeCopies(list); } finally { setBusy(null); } };
  const keepLabel = (d: StorageDuplicate) => {
    const keep = mods.get(d.keep)!;
    const newestKept = d.remove.every((id) => (mods.get(id)?.installedAt ?? 0) <= keep.installedAt);
    return newestKept ? t("Keep newest") : t("Keep the one on");
  };
  return (
    <Panel title={t("Mods installed twice")} icon="layers" id="disk-dupes" count={all.length || undefined}
      actions={<>
        {all.length > 0 && <ViewSwitch value={view} onChange={setView} />}
        {same.length > 1 && <Button size="sm" busy={busy === "all"} onClick={() => void run("all", same)}
          title={t("Keeps one copy of each mod with the same files and moves the others to the trash. Undo puts them back")}>{t("Keep one of each")}</Button>}
      </>}>
      {all.length > 0 && <ListBar q={ls.q} onQ={ls.setQ} placeholder={t("Search mods, characters, or folders")} sort={ls.sort} onSort={ls.setSort}
        sorts={sortOptions(["size", "date", "name"])} filtered={ls.filtered} onClear={ls.clear} filters={[
          sc === "all" && gameFilter(report.duplicates.map((d) => d.game), ls.f.game, (v) => ls.setF("game", v)),
          { value: ls.f.kind, onChange: (v) => ls.setF("kind", v as DupKind), title: t("Kind of copy"), options: [
            { value: "all", label: t("Every kind of copy") }, { value: "same", label: t("Same files") }, { value: "download", label: t("Same download, edited since") }] },
          { value: ls.f.size, options: sizeOptions(), onChange: (v) => ls.setF("size", v as SizePick), title: t("Space to free") },
        ]} />}
      {!all.length
        ? (report.complete ? <p className="hint">{t("No mod is installed twice.")}</p>
          : <p className="hint row"><span>{measuring ? t("Copies are compared in the background, once the other folders are measured.") : t("Copies are compared the next time you open Storage.")}</span>
            {!measuring && <Button size="sm" icon="refresh" onClick={() => void measure()} title={t("Measures every folder now, in the background")}>{t("Compare now")}</Button>}</p>)
        : !groups.length
          ? <p className="hint">{t("No mod matches. Clear filters shows them all again.")}</p>
          : <ul className="st-dupes">
            {groups.map((d) => {
              const key = `${d.game}:${d.keep}`;
              return (
                <li key={key} className="st-dupe">
                  <div className="st-dupe-h">
                    <span className="hint">{d.kind === "same"
                      ? t("Same files, {size} to free", { size: formatBytes(d.bytes) })
                      : t("Same GameBanana download, but the files differ now. One may have been edited or fixed since. {size} to free", { size: formatBytes(d.bytes) })}{sc === "all" ? ` · ${shortOf(d.game)}` : ""}</span>
                    <Button size="sm" busy={busy === key} onClick={() => void run(key, [d])} title={t("Moves the other copies to the trash. Undo puts them back")}>{keepLabel(d)}</Button>
                  </div>
                  <ThumbList items={copies(d)} view={view} label={t("Copies of {mod}", { mod: mods.get(d.keep)!.name })} min="11rem" />
                </li>
              );
            })}
          </ul>}
    </Panel>
  );
}

// ── backups ──

/** The mod a backup belongs to, for its name and picture. `removed`: it's in Mods › Trash now. */
interface BkMod { id: string; game: GameId; name: string; character: string | null; preview: string | null; thumb: string | null; nsfw: boolean; removed: boolean }
/** `error`: why the last read of the backups folder failed. */
interface Bk { list: BackupEntry[] | null; loading: boolean; mods: Map<string, BkMod>; error: string | null }
let bk: Bk = { list: null, loading: false, mods: new Map(), error: null };
const bkSubs = new Set<() => void>();
const setBk = (p: Partial<Bk>) => { bk = { ...bk, ...p }; bkSubs.forEach((f) => f()); };
const useBackups = () => useSyncExternalStore((f) => { bkSubs.add(f); return () => bkSubs.delete(f); }, () => bk);
const bkKey = (game: string, modId: string) => `${game}:${modId}`;

/** The mods that mod backups belong to, from each game's library and trash. A game that can't be read is left out. */
async function backupMods(list: BackupEntry[]): Promise<Map<string, BkMod>> {
  const out = new Map<string, BkMod>();
  const games = [...new Set(list.filter((e) => e.kind === "mod" && e.game && e.modId).map((e) => e.game as GameId))];
  await Promise.all(games.map(async (game) => {
    const [mods, gone] = await Promise.all([library.list(game).catch(() => []), library.archive(game).catch(() => [])]);
    for (const m of gone) out.set(bkKey(game, m.modId), { id: m.modId, game, name: m.name, character: m.character, preview: m.preview, thumb: null, nsfw: m.nsfw, removed: true });
    for (const m of mods) out.set(bkKey(game, m.id), { id: m.id, game, name: m.name, character: m.character, preview: m.preview, thumb: m.thumb ?? null, nsfw: m.nsfw, removed: false });
  }));
  return out;
}

/** Read what's in the backups folder. It runs with each measure, and after a restore. */
async function loadBackups() {
  if (bk.loading) return;
  setBk({ loading: true });
  try {
    const list = await backups.entries();
    setBk({ list, mods: await backupMods(list), error: null });
  }
  // the panel says it with Try again; a list read before stays, since it isn't known to be wrong
  catch (e) { setBk({ error: errorText(e) }); }
  finally { setBk({ loading: false }); }
}

/** The backups folder, from the measure (each backups row points at it), for when the folder can't be listed. */
const backupsFolder = (r: StorageReport | null) =>
  [...(r?.app ?? []), ...(r?.games.flatMap((g) => g.items) ?? [])].find((i) => i.key === "backups" && i.path)?.path ?? null;

function backupTitle(e: BackupEntry): string {
  switch (e.kind) {
    case "mod": return e.label ? tb(e.label) : t("Mod files");
    case "database": return t("Daily copy of gachamod's database");
    case "settings": return t("Settings from before an import");
    case "reset": return t("Old data from Reset gachamod");
    default: return e.id;
  }
}

function backupTip(e: BackupEntry): string {
  switch (e.kind) {
    case "mod": return t("The mod's files from before this change. Restore puts them back");
    case "database": return t("gachamod copies the database once a day and keeps the last five");
    case "settings": return t("Taken before settings were brought in from a file. gachamod keeps the last ten");
    case "reset": return t("The database, trash, and settings that Reset gachamod moved aside");
    default: return t("Something else in the backups folder");
  }
}

/** The report's backup sizes without backups that were just moved to the Recycle Bin. */
function dropBackups(gone: BackupEntry[]) {
  patchReport((r) => {
    const games = new Set<string>(r.games.map((g) => g.game));
    const less = (items: StorageItem[], list: BackupEntry[]) => !list.length ? items : items
      .map((i) => (i.key !== "backups" ? i : { ...i, bytes: Math.max(0, i.bytes - list.reduce((s, e) => s + e.bytes, 0)), count: Math.max(0, i.count - list.length) }))
      .filter((i) => i.key !== "backups" || i.bytes > 0);
    return {
      ...r,
      games: r.games.map((g) => ({ ...g, items: less(g.items, gone.filter((e) => e.game === g.game)) })),
      app: less(r.app, gone.filter((e) => !e.game || !games.has(e.game))),
    };
  });
}

async function recycleBackups(list: BackupEntry[]) {
  try {
    const b = await backups.recycle(list.map((e) => e.id));
    toast(b ? t("Moved {size} of backups to the Recycle Bin", { size: formatBytes(b) }) : t("Those backups are already gone"));
    const gone = new Set(list.map((e) => e.id));
    setBk({ list: (bk.list ?? []).filter((e) => !gone.has(e.id)) });
    dropBackups(list);
  } catch (e) { toast(errorText(e), true); void loadBackups(); }
}

/** Put a mod's files back from a backup. Undo brings the change back (the restore takes a backup of its own). */
async function restoreBackup(e: BackupEntry) {
  const refresh = () => { if (e.game) emitApp({ type: "library-refresh", game: e.game as GameId }); void loadBackups(); };
  try {
    let back = await backups.restore(e.id);
    refresh();
    const flip = async () => { back = await backups.restore(back.id); refresh(); };
    record({ label: t("Restored a mod's files from a backup"), undo: flip, redo: flip });
  } catch (err) { toast(errorText(err), true); }
}

type BkAge = "7" | "30" | "all";

const BK_ICON: Record<BackupEntry["kind"], IconName> = { mod: "mods", database: "database", settings: "settings", reset: "history", other: "file" };

export function BackupsPanel({ onPage }: { onPage?: boolean }) {
  const { list, mods, error, loading } = useBackups();
  const { report } = useStorage();
  const sc = useScope();
  const adult = useAdult();
  const ls = useListState("storage.backups", { sort: "date-desc", f: { kind: "all", game: "all", age: "any" as AgePick, size: "any" as SizePick } });
  const [view, setView] = useListView("storage.backups");
  const [age, setAge] = useState<BkAge>("30");
  const [busy, setBusy] = useState<string | null>(null);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  // a panel drawn by itself (a search result) reads the folder the first time it shows; the page's own waits for a measure
  useEffect(() => { if (!onPage && !bk.list && !bk.loading) void loadBackups(); }, [onPage]);

  const game = sc !== "all" ? sc : ls.f.game;
  const mine = useMemo(() => (list ?? []).filter((e) => game === "all" || e.game === game), [list, game]);
  const modOf = (e: BackupEntry) => (e.kind === "mod" && e.game && e.modId ? mods.get(bkKey(e.game, e.modId)) : undefined);
  const words = searchWords(ls.q);
  const titleOf = (e: BackupEntry) => modOf(e)?.name ?? backupTitle(e);
  const found = sortList(mine.filter((e) => {
    const m = modOf(e);
    return (ls.f.kind === "all" || e.kind === ls.f.kind) && ageFits(e.at, ls.f.age) && sizeFits(e.bytes, ls.f.size)
      && matchesSearch(words, backupTitle(e), m?.name, m?.character, e.game ? nameOf(e.game as GameId) : null, e.path);
  }), ls.sort, { size: (e) => e.bytes, date: (e) => e.at, name: titleOf });
  const cut = age === "all" ? Infinity : Date.now() / 1000 - Number(age) * 86_400;
  const old = mine.filter((e) => e.at < cut);
  const oldBytes = old.reduce((s, e) => s + e.bytes, 0);
  const folder = list?.[0]?.path.replace(/[\\/][^\\/]*$/, "") ?? (error ? backupsFolder(report) : null);
  const openFolder = () => { if (folder) shell.openPath(folder).catch((e) => toast(errorText(e), true)); };
  const run = async (key: string, f: () => Promise<void>) => { setBusy(key); try { await f(); } finally { setBusy(null); } };
  const kinds = [...new Set((list ?? []).map((e) => e.kind))];
  const kindLabel: Record<BackupEntry["kind"], string> = { mod: t("Mod files"), database: t("Database copies"), settings: t("Settings"), reset: t("Reset data"), other: t("Other") };

  const items: ThumbItem[] = found.map((e) => {
    const m = modOf(e);
    const g = sc === "all" && e.game ? shortOf(e.game as GameId) : "";
    return {
      key: e.id,
      // a mod's backup is named after the mod, with the change under it; one of a mod that's gone says what changed
      title: m ? m.name : backupTitle(e),
      sub: <>{[m ? backupTitle(e) : "", m?.character ?? "", m?.removed ? t("Removed mod") : "", g].filter(Boolean).join(" · ")}<FolderLine path={e.path} /></>,
      meta: <>{sizeMeta(e.bytes, e.kind === "mod" ? e.files : 0)}<span title={new Date(e.at * 1000).toLocaleString()}><Icon name="clock" />{timeAgo(e.at)}</span></>,
      picture: m ? pictureOf(m, adult) : { src: null, icon: BK_ICON[e.kind] },
      open: m && !m.removed ? () => openMod(m) : undefined,
      tip: m && !m.removed ? t("{tip}. Enter opens the mod in Mods", { tip: backupTip(e) }) : backupTip(e),
      actions: <>
        {e.kind === "mod" && <Button size="sm" variant="ghost" busy={busy === `r:${e.id}`} onClick={() => void run(`r:${e.id}`, () => restoreBackup(e))}
          title={t("Puts the mod's files back as they were before this change. Undo brings the change back")}>{t("Restore")}</Button>}
        <IconButton size="sm" icon="folder" label={t("Show in Explorer")} onClick={() => reveal(e.path)} />
        <IconButton size="sm" icon="trash" label={t("Move to Recycle Bin")} disabled={busy === `d:${e.id}`} onClick={() => void run(`d:${e.id}`, () => recycleBackups([e]))} />
      </>,
    };
  });

  return (
    <Panel title={t("Backups")} icon="history" id="disk-backups" count={found.length || undefined}
      actions={<>
        <ViewSwitch value={view} onChange={setView} />
        {folder && <IconButton size="sm" icon="folder" label={t("Open the backups folder")} onClick={openFolder} />}
      </>}>
      {error && (
        <p className="hint row"><span>{t("Couldn't read the backups folder: {error}", { error })}</span>
          <Button size="sm" icon="refresh" busy={loading} onClick={() => void loadBackups()} title={t("Read the backups folder again")}>{t("Try again")}</Button>
          {folder && <Button size="sm" variant="ghost" icon="folder" onClick={openFolder}>{t("Open folder")}</Button>}</p>
      )}
      {!!list?.length && <ListBar q={ls.q} onQ={ls.setQ} placeholder={t("Search backups, mods, or folders")} sort={ls.sort} onSort={ls.setSort}
        sorts={sortOptions(["date", "size", "name"])} filtered={ls.filtered} onClear={ls.clear} filters={[
          sc === "all" && gameFilter((list ?? []).flatMap((e) => (e.game ? [e.game as GameId] : [])), ls.f.game, (v) => ls.setF("game", v)),
          { value: ls.f.kind, onChange: (v) => ls.setF("kind", v), title: t("Kind of backup"),
            options: [{ value: "all", label: t("Every kind") }, ...kinds.map((k) => ({ value: k, label: kindLabel[k] }))] },
          { value: ls.f.age, options: ageOptions(), onChange: (v) => ls.setF("age", v as AgePick), title: t("Made") },
          { value: ls.f.size, options: sizeOptions(), onChange: (v) => ls.setF("size", v as SizePick), title: t("Size") },
        ]} />}
      {!list
        ? (error ? null : <Waiting what={t("Reading backups")} />)
        : !mine.length
          ? <p className="hint">{t("No backups.")}</p>
          : <>
            {items.length
              ? <ThumbList items={items} view={view} label={t("Backups")} page={15} reset={`${game}:${ls.key}`} min="12rem" selected={picked} onSelect={setPicked} />
              : <p className="hint">{t("No backup matches. Clear filters shows them all again.")}</p>}
            <SelectionBar count={found.filter((e) => picked.has(e.id)).length} onClear={() => setPicked(new Set())} label={t("Selected backups")}>
              <Button size="sm" variant="danger" icon="trash" busy={busy === "sel"}
                onClick={() => { const sel = found.filter((e) => picked.has(e.id)); setPicked(new Set()); void run("sel", () => recycleBackups(sel)); }}
                title={t("Moves these backups to the Recycle Bin. gachamod can't undo their changes after that")}>{t("Move to Recycle Bin")}</Button>
            </SelectionBar>
            <div className="st-bk-clear">
              <Select value={age} onChange={setAge} title={t("Which backups to move to the Recycle Bin")} options={[
                { value: "7", label: t("Older than a week") },
                { value: "30", label: t("Older than a month") },
                { value: "all", label: t("All backups") },
              ]} />
              <span className="hint">{old.length ? tn(old.length, "{n} backup, {size}", "{n} backups, {size}", { size: formatBytes(oldBytes) }) : t("None")}</span>
              <Button size="sm" disabled={!old.length} busy={busy === "old"} onClick={() => void run("old", () => recycleBackups(old))}
                title={t("Moves these backups to the Recycle Bin. gachamod can't undo their changes after that")}>{t("Move to Recycle Bin")}</Button>
            </div>
          </>}
    </Panel>
  );
}

// the page itself; its panels ("Disk space", "Biggest mods", "Mods installed twice", "Picture and window caches",
// "Backups") are listed by settingsSearch.ts
registerCommands("storage", () => [
  { id: "page:storage", title: t("Storage"), section: "Pages", icon: "box", where: t("Settings"),
    keywords: "disk space storage size cleanup clean free space duplicates big biggest", run: () => go({ view: "settings", section: "disk" }) },
]);
