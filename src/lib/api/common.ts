// Skeleton commands every area uses. Owner: skeleton.
import { HOLD } from "../activity";
import { clickWork } from "../clickWait";
import { t } from "../i18n";
import { call, inTauri, listen } from "../tauri";
import type { NextStep } from "./online";
import { EVENTS, type GameId } from "./types";
import type { AiTask } from "../ai";
import type { Route } from "../store";

/** A message for a toast from the backend. `open`: the mod it is about (an install), which the toast offers to open. */
export interface ToastEvent {
  text: string; bad?: boolean; open?: { game: GameId; modId: string; /** Its GameBanana page. */ page?: number | null } | null;
  /** A new install (not an update): these mods are turned on next, by the "Turn on new mods" setting. */
  installed?: string[];
  /** The menu over the game does what comes after it, not gachamod's own window. */
  menu?: boolean;
  /** They came from a .gmod file: a profile turns them on, or the player. */
  asSent?: boolean;
  /** A download that failed: its game and queue item, so the toast can offer a fix, and the file when it is kept. `page`: the site
   *  refused gachamod, and this page has the file. */
  failed?: { game: GameId; item: number; file?: string | null; page?: string | null };
  /** A folder the install put files in outside Mods (ShaderFixes), for a button that shows it. */
  reveal?: string | null;
  /** The files went into the mod in `open`: the backup that takes them out again. */
  undo?: string | null;
  /** `file` took the place of the one the mod had: the copy with that one is in the trash under this id. `how`: an update, the same file
   *  once more, or another one that the player picked. */
  replaced?: { trash: number; file: string; how: "update" | "again" | "swap" } | null;
  /** Nothing went in, as the mod in `open` has the same files: the row that can install them again. */
  here?: number | null;
  /** A download that isn't a mod for the game's loader: its row, the file, and what gachamod can do with it. */
  elsewhere?: { item: number; game: GameId; file?: string | null; next?: NextStep | null } | null;
  /** About a game that runs or ran (gacha-core launch/loaded.rs): `about` says which buttons it gets (screens/home/gameNews.ts). */
  news?: { game: GameId; about: "without" | "closed" | "kick" | "other-loader"; detail?: string | null } | null;
}

export const app = {
  info: () => call<{ name: string; version: string }>("app_info"),
  /** What the app was started with (a link or a .gmod file), once. */
  startupOpened: () => call<Opened[]>("startup_opened"),
  /** Bring the main window up, as after a quickstart that started gachamod hidden (src-tauri background.rs). */
  showWindow: () => call<void>("app_show"),
  /** Close the window: to the background or quit, as "app.background" says. `byGame`: because the game starts (Close gachamod when the
   *  game starts), which goes to the background unless the player chose to quit. */
  close: (byGame: boolean) => call<void>("app_close", { byGame }),
  /** The tray icon's words were saved (setting `tray.labels`): an icon that is up takes them. */
  trayWords: () => call<void>("app_tray_words"),
  onDeepLink: (cb: (p: { url: string }) => void) => listen<{ url: string }>(EVENTS.deepLink, cb),
  onOpenFile: (cb: (p: { path: string }) => void) => listen<{ path: string }>(EVENTS.openFile, cb),
  /** `open`: the mod the toast is about (an install), so it can offer to open it. */
  onToast: (cb: (p: ToastEvent) => void) => listen<ToastEvent>(EVENTS.toast, cb),
  /** The menu over a game handed something to the app's own window (skinMenu.openInApp), which is in front now. */
  onGo: (cb: (p: GoEvent) => void) => listen<GoEvent>(EVENTS.go, cb),
};

/** What the menu over a game hands to the app's own window: a page to show, or a job for the AI helper. */
export interface GoEvent { game: GameId; route?: Route | null; ai?: AiTask | null }

/** What the window was opened with: a link or file from a start, a page the menu over a game handed over while the
 *  window was closed, or what the player has to know about this start (and the file it is about). */
export type Opened = { kind: "link"; url: string } | { kind: "file"; path: string } | ({ kind: "go" } & GoEvent) | { kind: "note"; text: string; file: string };

/** Small string settings kept in the app's database. Keys are dotted: "ui.nsfw", "zzz.oneSkin". */
export const settings = {
  get: (key: string) => call<string | null>("settings_get", { key }),
  set: (key: string, value: string) => call<void>("settings_set", { key, value }),
  async getJson<T>(key: string, fallback: T): Promise<T> {
    try { const v = await settings.get(key); return v ? (JSON.parse(v) as T) : fallback; } catch { return fallback; }
  },
  setJson: (key: string, value: unknown) => settings.set(key, JSON.stringify(value)),
};

export const shell = {
  openPath: (path: string) => call<void>("open_path", { path }),
  revealPath: (path: string) => call<void>("reveal_path", { path }),
  openUrl: (url: string) => call<void>("open_url", { url }),
};

/** What was pressed for a file dialog waits while it's open (it can sit behind the window). Closing it without a pick
 *  isn't a job done. */
async function asked<T>(what: string, answer: Promise<T | null>): Promise<T | null> {
  const end = clickWork({ what, hold: HOLD.dialog });
  try { const r = await answer; end(r === null ? undefined : true); return r; } catch (e) { end(false, e); throw e; }
}

/** Native file dialogs (Tauri's dialog plugin). Outside Tauri nothing opens and they resolve to null. */
export const dialogs = {
  pickFiles(opts: { title?: string; extensions?: string[]; multiple?: boolean; directory?: boolean; defaultPath?: string } = {}): Promise<string[] | null> {
    return asked(opts.directory ? t("Waiting for you to pick a folder") : t("Waiting for you to pick a file"), (async () => {
      if (!inTauri()) return call<null>("demo_dialog");
      const { open } = await import("@tauri-apps/plugin-dialog");
      const r = await open({ title: opts.title, multiple: opts.multiple ?? false, directory: opts.directory ?? false, defaultPath: opts.defaultPath,
        filters: opts.extensions ? [{ name: opts.extensions.join(", "), extensions: opts.extensions }] : undefined });
      if (r === null) return null;
      return Array.isArray(r) ? r : [r];
    })());
  },
  async pickFolder(title?: string): Promise<string | null> {
    const r = await dialogs.pickFiles({ title, directory: true });
    return r?.[0] ?? null;
  },
  saveFile(opts: { title?: string; defaultPath?: string; extensions?: string[] } = {}): Promise<string | null> {
    return asked(t("Waiting for you to pick where to save it"), (async () => {
      if (!inTauri()) return call<null>("demo_dialog");
      const { save } = await import("@tauri-apps/plugin-dialog");
      return save({ title: opts.title, defaultPath: opts.defaultPath, filters: opts.extensions ? [{ name: opts.extensions.join(", "), extensions: opts.extensions }] : undefined });
    })());
  },
};

/** An asset address of a file on another computer ("http://asset.localhost/%5C%5Chost%5Cshare%5Ca.png"). A mod's own
 *  details can name one as its picture, and reading it makes Windows sign in to that host. */
function assetOnNetwork(url: string): boolean {
  try {
    const u = new URL(url);
    return (u.protocol === "asset:" || u.hostname.startsWith("asset.")) && /^[\\/]{2}/.test(decodeURIComponent(u.pathname.slice(1)));
  } catch { return true; }
}

/** A local file as an image URL the webview can show (Tauri's asset protocol). Remote URLs pass through. */
export function fileUrl(pathOrUrl: string | null | undefined): string | undefined {
  if (!pathOrUrl) return undefined;
  if (/^(data:|blob:)/.test(pathOrUrl)) return pathOrUrl;
  if (/^(https?:|asset:)/.test(pathOrUrl)) return assetOnNetwork(pathOrUrl) ? undefined : pathOrUrl;
  const internals = (window as unknown as { __TAURI_INTERNALS__?: { convertFileSrc?: (p: string, proto?: string) => string } }).__TAURI_INTERNALS__;
  return internals?.convertFileSrc ? internals.convertFileSrc(pathOrUrl, "asset") : undefined;
}

/** A copy of a mod's files taken right before the app changed them (crates/gacha-core/src/backups.rs). */
export interface Backup { id: string; game: string; modId: string; modDir: string; files: string[]; created: string[]; label: string; at: number;
  /** Taken before a fix (hash swap, ORFix call, fixer run), as opposed to gachamod's own edits like in-game switching. */
  fix?: boolean;
  /** The mod's files are as they were before this change. Only from backups.list for one mod. */
  undone?: boolean;
  /** The mod's files moved since (split, combined, a part turned off), so restoring is refused. Only from backups.list
   *  for one mod. */
  moved?: boolean }

/** Undo for file changes: every command that edits a mod's files returns the Backup it took; restoring it puts the
 *  files back and returns a backup of the changed state, which restores the change again (redo). */
export const backups = {
  restore: (id: string) => call<Backup>("backup_restore", { id }),
  list: (game?: string | null, modId?: string | null) => call<Backup[]>("backup_list", { game: game ?? null, modId: modId ?? null }),
  /** Everything in the backups folder, newest first. */
  entries: () => call<BackupEntry[]>("backup_entries"),
  /** Move backups (entry ids) to the Recycle Bin. Returns the bytes moved. */
  recycle: (ids: string[]) => call<number>("backup_recycle", { ids }),
};

/** Something in the backups folder (crates/gacha-core/src/backups.rs `Entry`). */
export interface BackupEntry {
  /** Its file or folder name in the backups folder. */
  id: string;
  /** "mod": a mod's files from before a change. "database": the daily copy of gachamod's database. "settings":
   *  settings from before an import. "reset": the old data Reset gachamod moved aside. */
  kind: "mod" | "database" | "settings" | "reset" | "other";
  /** For "mod": the game, the mod and what the change was ("Rebound F6 to F7"). */
  game: string | null;
  modId: string | null;
  label: string | null;
  /** When it was taken, in seconds. */
  at: number;
  bytes: number;
  /** Files copied ("mod"), or files inside it. */
  files: number;
  path: string;
}
