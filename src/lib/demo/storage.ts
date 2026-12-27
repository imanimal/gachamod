// Demo handlers for Settings › Storage (lib/api/storage.ts): sizes from the demo library plus believable numbers for the
// folders around it. Owner: SYSTEM area.
import type { BackupEntry, CleanupAuto, CleanupCandidate, CleanupReason, ModChange, ModEntry, StorageCategory, StorageDuplicate, StorageGame, StorageItem, StorageMod, StorageReport, StorageStep, UnusedSetting } from "../api";
import { call, demoEmit, registerDemo } from "../tauri";
import { demoDb, demoNow, demoWait } from "./db";

const MB = 1024 * 1024;
const GB = 1024 * MB;

const CATEGORY: Record<string, StorageCategory> = {
  "mods-on": "on", "mods-off": "off", trash: "trash", archives: "downloads", parts: "downloads", backups: "backups",
  "shader-cache": "loader", "frame-dumps": "loader", log: "loader", "live-menu": "loader", loader: "loader", xxmi: "loader", others: "others",
  originals: "backups",
};
const item = (key: string, bytes: number, count: number, path: string | null, name: string | null = null): StorageItem =>
  ({ key, category: CATEGORY[key] ?? "app", bytes: Math.round(bytes), count, path, name });

const DATA = "C:\\Users\\Player\\AppData\\Roaming\\app.gachamod.desktop";

/** Extra folders per game: [archives, shader cache, log, backups, frame dumps, loader files]. */
const EXTRA: Record<string, [number, number, number, number, number, number]> = {
  zzz: [1.3 * GB, 640 * MB, 2 * MB, 85 * MB, 0, 96 * MB],
  gi: [220 * MB, 410 * MB, 148 * MB, 30 * MB, 1.6 * GB, 104 * MB],
  ww: [0, 190 * MB, 1 * MB, 4 * MB, 0, 88 * MB],
  ef: [0, 60 * MB, 0, 0, 0, 72 * MB],
};

/** Things Clear deletes, so the demo's rows go when cleared: the shared ones by key, a game's copies and menu pictures by game. */
const APP: Record<string, number> = { thumbs: 48 * MB, cache: 22 * MB, staging: 36 * MB, icons: 480 * 1024, media: 1.2 * MB, "extension-data": 24 * 1024, webview: 210 * MB, "logs-old": 1.2 * MB, "nrmm-trash": 85 * MB };
const ORIGINALS: Record<string, number> = { zzz: 180 * 1024, gi: 40 * 1024 };
const MENU: Record<string, number> = { zzz: 38 * MB };

let cancelled = false;

/** What's in the demo's backups folder: mod files from before a change, the database's daily copies and settings. */
const day = 86_400;
let demoBackups: BackupEntry[] | null = null;
function backupList(): BackupEntry[] {
  if (demoBackups) return demoBackups;
  const now = demoNow();
  // each belongs to one of the demo's mods, so the list shows its name and picture
  const mod = (id: string, game: string, label: string, ago: number, bytes: number, files: number, nth = 0): BackupEntry =>
    ({ id, kind: "mod", game, modId: demoDb.mods.get(game)?.[nth]?.id ?? id, label, at: now - ago, bytes: Math.round(bytes), files, path: `${DATA}\\backups\\${id}` });
  const file = (id: string, kind: BackupEntry["kind"], ago: number, bytes: number): BackupEntry =>
    ({ id, kind, game: null, modId: null, label: null, at: now - ago, bytes: Math.round(bytes), files: 1, path: `${DATA}\\backups\\${id}` });
  demoBackups = [
    mod("1795050090115-59", "zzz", "Before switching Casual Velina in game", 3600, 85 * 1024, 2),
    mod("1794902119116-9", "zzz", "Rebound F6 to F7 in Ellen Joe Maid", 2 * day, 12 * 1024, 1, 1),
    file("gachamod-2026-11-19.sqlite", "database", day, 5.6 * MB),
    mod("1794739512091-0", "zzz", "Ran ZZZ Mod Fixer on Belle Schoolgirl", 5 * day, 264 * MB, 146, 2),
    file("settings-2026-11-12-101010.000.json", "settings", 8 * day, 140 * 1024),
    mod("1794600000000-3", "gi", "Fixed hashes in Raiden Shogun Kimono for the new game version", 40 * day, 22 * MB, 4),
  ];
  return demoBackups;
}

async function report(full: boolean): Promise<StorageReport> {
  const games: StorageGame[] = [];
  const mods: ModEntry[] = [];
  for (const g of demoDb.games.filter((x) => x.modsDir)) {
    const list = await call<ModEntry[]>("library_list", { game: g.id });
    mods.push(...list);
    const on = list.filter((m) => m.enabled), off = list.filter((m) => !m.enabled);
    const items: StorageItem[] = [
      item("mods-on", on.reduce((s, m) => s + m.sizeBytes, 0), on.length, g.modsDir),
      item("mods-off", off.reduce((s, m) => s + m.sizeBytes, 0), off.length, g.modsDir),
    ];
    const x = EXTRA[g.id];
    if (full && x) {
      const [archives, cache, log, backups, dumps, loader] = x;
      items.push(item("archives", archives, Math.round(archives / (90 * MB)), `${DATA}\\downloads\\${g.id}`), item("shader-cache", cache, Math.round(cache / (40 * 1024)), `${g.importerDir}\\ShaderCache`),
        item("log", log, 1, `${g.importerDir}\\d3d11_log.txt`), item("backups", backups, Math.round(backups / (3 * MB)), `${DATA}\\backups`),
        item("frame-dumps", dumps, Math.round(dumps / (2 * MB)), g.importerDir), item("loader", loader, 140, g.importerDir));
      if (g.id === "gi") items.push(item("others", 2.1 * GB, 31, "C:\\Users\\Player\\Documents\\XXMM\\GIMI", "XX Mod Manager"));
      if (g.id === "zzz") items.push(item("trash", 340 * MB, 3, `${DATA}\\trash\\zzz`), item("parts", 46 * MB, 1, `${DATA}\\downloads\\zzz`));
      items.push(item("originals", ORIGINALS[g.id] ?? 0, Math.round((ORIGINALS[g.id] ?? 0) / 8192), `${DATA}\\originals\\${g.id}`),
        item("live-menu", MENU[g.id] ?? 0, Math.round((MENU[g.id] ?? 0) / (4 * MB)), `${g.modsDir}\\gachamod live`));
    }
    const kept = items.filter((i) => i.bytes > 0).sort((a, b) => b.bytes - a.bytes);
    games.push({ game: g.id, bytes: kept.reduce((s, i) => s + i.bytes, 0), items: kept });
  }
  games.sort((a, b) => b.bytes - a.bytes);
  const app = full ? [
    item("xxmi", 312 * MB, 1840, "C:\\Users\\Player\\AppData\\Roaming\\XXMI Launcher"), item("thumbs", APP.thumbs!, 212, `${DATA}\\cache\\thumbs`),
    item("cache", APP.cache!, 40, `${DATA}\\cache`), item("database", 6.4 * MB, 2, `${DATA}\\gachamod.sqlite`), item("backups", 31 * MB, 6, `${DATA}\\backups`),
    item("logs", 3.1 * MB, 9, `${DATA}\\logs`), item("archive", 9 * MB, 18, `${DATA}\\archive`), item("staging", APP.staging!, 6, `${DATA}\\staging`),
    item("icons", APP.icons!, 4, `${DATA}\\icons`), item("media", APP.media!, 3, `${DATA}\\media`), item("extension-data", APP["extension-data"]!, 2, `${DATA}\\extension-data`),
    item("webview", APP.webview!, 1900, "C:\\Users\\Player\\AppData\\Local\\app.gachamod.desktop\\EBWebView"),
    item("webview-data", 46 * MB, 320, "C:\\Users\\Player\\AppData\\Local\\app.gachamod.desktop\\EBWebView"),
    item("login", 38 * MB, 410, `${DATA}\\gb-login`), item("ai", 1024, 1, `${DATA}\\ai`), item("extensions-trash", 2 * MB, 12, `${DATA}\\trash\\extensions`),
    item("nrmm-trash", APP["nrmm-trash"]!, 96, `${DATA}\\trash\\nrmm`), item("other", 2 * 1024, 1, `${DATA}\\look.json`, "look.json"),
  ].filter((i) => i.bytes > 0).sort((a, b) => b.bytes - a.bytes) : [];

  const out: StorageMod[] = mods.map((m) => ({ id: m.id, game: m.game, name: m.name, character: m.character, enabled: m.enabled, bytes: m.sizeBytes, files: m.fileCount,
    path: m.path, installedAt: m.installedAt, preview: m.preview, thumb: m.thumb ?? null, nsfw: m.nsfw })).sort((a, b) => b.bytes - a.bytes);
  const chars = new Map<string, { game: string; name: string | null; bytes: number; mods: number; enabled: number }>();
  for (const m of mods) {
    const k = `${m.game}\u0000${m.character ?? ""}`;
    const c = chars.get(k) ?? { game: m.game, name: m.character, bytes: 0, mods: 0, enabled: 0 };
    c.bytes += m.sizeBytes; c.mods++; if (m.enabled) c.enabled++;
    chars.set(k, c);
  }
  // two copies of one Ellen mod with the same files, and one GameBanana download installed twice
  const duplicates: StorageDuplicate[] = [];
  if (full) {
    const zzz = out.filter((m) => m.game === "zzz");
    const [a, b, c, d] = [zzz[2], zzz[5], zzz[8], zzz[11]];
    if (a && b) duplicates.push({ game: "zzz", kind: "same", keep: a.id, remove: [b.id], bytes: b.bytes });
    if (c && d) duplicates.push({ game: "zzz", kind: "download", keep: c.id, remove: [d.id], bytes: d.bytes });
  }
  return {
    total: games.reduce((s, g) => s + g.bytes, 0) + app.reduce((s, i) => s + i.bytes, 0),
    games, app, mods: out, characters: [...chars.values()].sort((a, b) => b.bytes - a.bytes), duplicates,
    trashDays: Number(demoDb.settings.get("trash.days") ?? 0), trashOverdue: full ? 120 * MB : 0, keepArchives: demoDb.settings.get("downloads.keep") === "1",
    complete: full && !cancelled, measuredAt: demoNow(),
  };
}

// ── Mods cleanup ──

/** "Clear unused mods after". The demo started keeping track 200 days ago, so its old mods count as unused. */
let unusedSetting: UnusedSetting = { days: 0, since: null, allowed: false, lastRun: null, tracked: null };

async function demoMods(game: string | null): Promise<ModEntry[]> {
  const out: ModEntry[] = [];
  for (const g of demoDb.games.filter((x) => x.modsDir && (!game || x.id === game))) out.push(...await call<ModEntry[]>("library_list", { game: g.id }));
  return out;
}

/** The demo's mods to clean up: off ones by when they were installed, two copies, an older version and a broken mod. */
async function demoCandidates(days: number, game: string | null, onlyUnused = false): Promise<CleanupCandidate[]> {
  const now = demoNow();
  const mods = await demoMods(game);
  const found = new Map<string, CleanupCandidate>();
  const add = (m: ModEntry, r: Omit<CleanupReason, "days" | "other" | "otherName" | "detail"> & Partial<CleanupReason>) => {
    const c = found.get(m.id) ?? { game: m.game, id: m.id, name: m.name, character: m.character, enabled: m.enabled, bytes: m.sizeBytes, path: m.path,
      installedAt: m.installedAt, lastOn: m.enabled ? now : null, preview: m.preview, thumb: m.thumb ?? null, nsfw: m.nsfw, favorite: m.favorite, reasons: [] };
    c.reasons.push({ days: null, other: null, otherName: null, detail: null, ...r });
    found.set(m.id, c);
  };
  const tracked = unusedSetting.tracked ?? now - 200 * 86_400;
  const base = Math.max(tracked, unusedSetting.since ?? 0);
  if (days > 0) {
    for (const m of mods.filter((x) => !x.enabled && !x.favorite)) {
      const idle = Math.floor((now - Math.max(base, m.installedAt)) / 86_400);
      if (idle >= days) add(m, { kind: "unused", days: idle });
    }
  }
  if (!onlyUnused) {
    const zzz = mods.filter((m) => m.game === "zzz").sort((a, b) => b.sizeBytes - a.sizeBytes);
    const pair = (keep: ModEntry | undefined, gone: ModEntry | undefined, kind: "copy" | "older", detail: string | null) => {
      if (keep && gone) add(gone, { kind, other: keep.id, otherName: keep.name, detail });
    };
    pair(zzz[2], zzz[5], "copy", "same");
    pair(zzz[8], zzz[11], "copy", "download");
    pair(zzz[3], zzz[14], "older", null);
    const broken = mods.find((m) => m.game === "gi" && !m.enabled);
    if (broken) add(broken, { kind: "broken", detail: "mod.ini needs Body.dds, which isn't in the mod folder, so that part can look wrong in game" });
  }
  return [...found.values()].sort((a, b) => b.bytes - a.bytes);
}

export function registerStorageDemo() {
  registerDemo({
    storage_measure: async ({ full }) => {
      cancelled = false;
      const say = (step: StorageStep["step"], game: string | null, done: number, total: number) => demoEmit("storage-progress", { step, game, done, total } satisfies StorageStep);
      say("mods", null, 0, full ? 8 : 1);
      if (full) {
        const steps: Array<[StorageStep["step"], string | null]> = [["data", null], ["loader", "zzz"], ["loader", "gi"], ["copies", "zzz"], ["copies", "gi"], ["others", "gi"], ["xxmi", null]];
        for (const [n, [s, g]] of steps.entries()) {
          if (cancelled) break;
          say(s, g, n + 1, steps.length + 1);
          await demoWait(700);
        }
      }
      return report(!!full);
    },
    storage_cancel: () => { cancelled = true; },
    storage_unused: async ({ days, allowed }) => {
      await demoWait(120);
      if (days !== null && days !== undefined) {
        const d = [30, 60, 90, 180].includes(Number(days)) ? Number(days) : 0;
        unusedSetting = { ...unusedSetting, days: d, since: unusedSetting.since ?? (d ? demoNow() - 120 * 86_400 : null) };
      }
      if (allowed !== null && allowed !== undefined) unusedSetting = { ...unusedSetting, allowed: !!allowed };
      return unusedSetting;
    },
    storage_cleanup_list: async ({ days, game }) => {
      await demoWait(900);
      return demoCandidates(Number(days), (game as string | null) ?? null);
    },
    storage_cleanup_auto: async () => {
      const none: CleanupAuto = { days: 0, ask: false, keepsFiles: true, candidates: [], moved: [] };
      const now = demoNow();
      if (!unusedSetting.days || (unusedSetting.lastRun && now - unusedSetting.lastRun < 82_800)) return none;
      unusedSetting = { ...unusedSetting, lastRun: now };
      const keepsFiles = Number(demoDb.settings.get("trash.days") ?? 0) > 0;
      const candidates = await demoCandidates(unusedSetting.days, null, true);
      const out: CleanupAuto = { days: unusedSetting.days, ask: false, keepsFiles, candidates, moved: [] };
      if (!candidates.length) return out;
      if (!unusedSetting.allowed || !keepsFiles) return { ...out, ask: true };
      for (const g of [...new Set(candidates.map((c) => c.game))]) {
        out.moved.push({ game: g, change: await call<ModChange>("mods_remove", { game: g, ids: candidates.filter((c) => c.game === g).map((c) => c.id) }) });
      }
      return out;
    },
    backup_entries: async () => {
      await demoWait(300);
      // the mods are read first, so the backups can name them
      if (!demoBackups) await Promise.all(["zzz", "gi"].map((game) => call<ModEntry[]>("library_list", { game }).catch(() => [])));
      return backupList();
    },
    backup_recycle: async ({ ids }) => {
      await demoWait(300);
      const gone = new Set(ids as string[]);
      const moved = backupList().filter((e) => gone.has(e.id)).reduce((s, e) => s + e.bytes, 0);
      demoBackups = backupList().filter((e) => !gone.has(e.id));
      return moved;
    },
    storage_clear: async ({ kind, game }) => {
      await demoWait(300);
      // "webview" is deleted at the next start, so its row stays
      const part = String(kind).endsWith("-gone") || kind === "media-unused" ? 0.3 : 1;
      const take = (table: Record<string, number>, key: string) => { const n = Math.round((table[key] ?? 0) * part); table[key] = (table[key] ?? 0) - n; return n; };
      const keyOf = String(kind).replace(/-gone$/, "").replace("media-unused", "media");
      if (kind === "webview") return APP.webview!;
      // the demo's cache is 210 MB, so only the smallest limit trims it
      if (kind === "webview-trim") return demoDb.settings.get("storage.window-cache") === "100" ? APP.webview! - 100 * MB : 0;
      if (kind === "log") { const x = EXTRA[String(game)]; const n = x?.[2] ?? 0; if (x) x[2] = 0; return n; }
      if (keyOf === "originals") {
        let n = 0;
        for (const id of game ? [String(game)] : Object.keys(ORIGINALS)) n += take(ORIGINALS, id);
        return n;
      }
      return take(APP, keyOf);
    },
    storage_remove_copies: ({ game, ids }) => call<ModChange>("mods_remove", { game, ids }),
    storage_recycle_archives: async ({ game }) => {
      await demoWait(400);
      const ids = game ? [String(game)] : Object.keys(EXTRA);
      let n = 0;
      for (const id of ids) { const x = EXTRA[id]; if (x) { n += x[0]; x[0] = 0; } }
      return Math.round(n);
    },
  });
}
