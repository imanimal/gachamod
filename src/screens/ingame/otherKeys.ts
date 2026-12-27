// Other apps' keys that are also gachamod's (lib/api/otherkeys.ts): one list shared by the note in Switch skins in
// game and the toasts that ask when gachamod starts and when a game starts, and the answers: "Use F9" (gachamod's
// key moves, the other app's stays), "Change Medal's key" (the other way round, where gachamod can) and "Keep F7"
// (stop asking). Owner: INGAME area.
import { useMemo, useSyncExternalStore } from "react";
import { errorText, games, otherKeys, shell, type AppKeyClash, type GameId, type KeptKey, type MedalCopy } from "../../lib/api";
import { record, toastUndo } from "../../lib/history";
import { stops, t, tb } from "../../lib/i18n";
import { go } from "../../lib/store";
import { held, isMenuWindow } from "../../lib/tauri";
import { toast, type ToastAction } from "../../ui/toast";
import { firstPage } from "../first/state";
import { liveReady, reloadLive } from "./data";

let list: AppKeyClash[] = [];
const subs = new Set<() => void>();
const subscribe = (f: () => void) => { subs.add(f); return () => { subs.delete(f); }; };

/** Read the clashes again. The other apps' settings are read each time, so a key changed there shows up. */
export async function reloadKeyClashes() {
  try { list = await otherKeys.clashes(); } catch { list = []; }
  subs.forEach((f) => f());
}

/** The choices to keep a key and the copies made of Medal's settings, for the list under the key that opens the menu. */
interface Kept { keys: KeptKey[]; copies: MedalCopy | null }
let kept: Kept = { keys: [], copies: null };

/** Read the kept choices and the copies again. */
export async function reloadKeptKeys() {
  const [keys, copies] = await Promise.all([otherKeys.kept().catch(() => [] as KeptKey[]), otherKeys.copies().catch(() => null)]);
  kept = { keys, copies };
  subs.forEach((f) => f());
}

export function useKeptKeys(): Kept {
  return useSyncExternalStore(subscribe, () => kept);
}

/** The clashes that hit this game's skin menu key or key list key. */
export function useKeyClashes(game: GameId): AppKeyClash[] {
  const all = useSyncExternalStore(subscribe, () => list);
  return useMemo(() => all.filter((c) => c.menuGames.includes(game) || c.keyListGames.includes(game)), [all, game]);
}

/** The "Use F9" answer: gachamod's key moves to the free key in every game that used the old one, and the other
 *  app's key stays as it is. Undo moves it back. */
export async function moveKey(c: AppKeyClash) {
  const free = c.suggestion;
  if (!free) return;
  const put = async (from: string, to: string) => {
    const m = await otherKeys.move(from, to);
    // the panels that show the key follow
    await Promise.all([...new Set([...m.menuGames, ...m.keyListGames])].filter(liveReady).map((g) => reloadLive(g)));
    await reloadKeyClashes();
    return m;
  };
  try {
    const m = await put(c.key, free);
    record({ label: t("{done}. {app} keeps {key}", { done: tb(m.text), app: c.app, key: c.key }), undo: () => put(free, c.key), redo: () => put(c.key, free) });
  } catch (e) {
    toast(errorText(e), true);
    void reloadKeyClashes();
  }
}

/** The "Change Medal's key" answer: the other app gets the free key and gachamod keeps its own. The backend says
 *  what to do when it can't (the app has to be closed first) and keeps a copy of the app's settings before the
 *  change. Undo puts the app's old key back, under the same rule. */
export async function changeOtherKey(c: AppKeyClash) {
  const free = c.otherKey;
  if (!free) return;
  const put = async (from: string, to: string, undo: boolean) => {
    const done = await otherKeys.change(c.appId, from, to, undo);
    await Promise.all([reloadKeyClashes(), reloadKeptKeys()]);
    return done;
  };
  try {
    const done = await put(c.key, free, false);
    const label = t("{done}. gachamod keeps {key}", { done: tb(done.text), key: c.key });
    const entry = record({ label, undo: () => put(free, c.key, true), redo: () => put(c.key, free, false) }, true);
    // the toast's second button shows the copy of the app's settings made before the change
    const backup = done.backup;
    toastUndo(entry, t("{label}.", { label }),
      backup ? { label: t("Show backup"), run: () => { shell.revealPath(backup).catch((e) => toast(errorText(e), true)); } } : undefined);
  } catch (e) {
    toast(errorText(e), true);
    void reloadKeyClashes();
  }
}

/** The "Keep F7" answer: both apps keep the key and gachamod stops asking. Undo brings the question back. The kept
 *  choices are listed under the key that opens the menu, each with "Ask again" (`askAgain`). */
export async function keepKey(c: AppKeyClash) {
  const put = async (on: boolean) => { await otherKeys.keep(c.appId, c.key, on); await Promise.all([reloadKeyClashes(), reloadKeptKeys()]); };
  try {
    await put(true);
    record({ label: t("Kept {key}, which {app} uses too", { key: c.key, app: c.app }), undo: () => put(false), redo: () => put(true) });
  } catch (e) { toast(errorText(e), true); }
}

/** "Ask again" on a kept choice: the question comes back the next time the app has the key. The row goes, so the
 *  change is recorded quietly (Ctrl+Z puts the choice back). */
export async function askAgain(k: KeptKey) {
  const put = async (on: boolean) => { await otherKeys.keep(k.appId, k.key, on); await Promise.all([reloadKeyClashes(), reloadKeptKeys()]); };
  try {
    await put(false);
    record({ label: t("Asked again about {key}, which {app} uses too", { key: k.key, app: k.app }), brief: t("Asked again about a key another app uses"), undo: () => put(true), redo: () => put(false) }, true);
  } catch (e) { toast(errorText(e), true); void reloadKeptKeys(); }
}

/** "Medal takes a screenshot on F7", without its full stop. */
const said = (c: Pick<KeptKey, "app" | "does" | "key" | "byDefault">): string => {
  const p = { app: c.app, does: tb(c.does), key: c.key };
  return c.byDefault ? t("{app} {does} on {key} by default", p) : t("{app} {does} on {key}", p);
};

/** "Medal takes a screenshot on F7." */
export const clashText = (c: Pick<KeptKey, "app" | "does" | "key" | "byDefault">): string => stops([said(c)], true);

/** The same with what the key does in gachamod: "Medal takes a screenshot on F7. gachamod's skin menu in the game opens
 *  with the same key." */
export function clashAsk(c: AppKeyClash): string {
  const menu = c.menuGames.length > 0, list = c.keyListGames.length > 0;
  return stops([said(c), menu && list ? t("gachamod's skin menu and key list in the game open with the same key")
    : menu ? t("gachamod's skin menu in the game opens with the same key")
    : list ? t("gachamod's key list in the game opens with the same key")
    : t("The same key switches a profile in gachamod")], true);
}

/** A profile hotkey is the player's pick, so that clash gets the way to its setting. */
const answer = (c: AppKeyClash): ToastAction => c.suggestion
  ? { label: t("Use {key}", { key: c.suggestion }), run: () => moveKey(c) }
  : { label: t("Hotkey settings"), run: () => go({ view: "settings", section: "hotkeys" }) };

/** Nothing is said or asked just now: no message on screen and no window open. Otherwise the question waits for the next start. */
const isQuiet = () => !document.querySelector(".toasts .toast, .overlay");

/** One toast per clash, with the button that moves gachamod's key and one that keeps it as it is (and stops asking).
 *  The backend stops after three per clash. `game`: only when one is about the skin menu in that game, which runs. */
async function askKeyClashes(game?: GameId) {
  // the first start asks one thing. This comes with the first Play
  if (firstPage() || !isQuiet()) return;
  if (game) {
    await reloadKeyClashes();
    if (!list.some((c) => c.menuGames.includes(game))) return;
  }
  let ask: AppKeyClash[];
  try { ask = await otherKeys.ask(); } catch { return; }
  for (const c of ask) toast(clashAsk(c), "info", answer(c), { label: t("Keep {key}", { key: c.key }), run: () => keepKey(c) });
}

/** By then the core knows whether a game that came up has its mods, which it says itself when it hasn't (gacha-core launch/loaded.rs). */
const SURE_MS = 60_000;

/** Ask a moment after the window shows (the opening screen is over by then), and once in each run of a game whose skin
 *  menu opens with the key, never while it runs without mods. Returns what stops it. */
export function watchKeyClashes(): () => void {
  if (isMenuWindow()) return () => {};
  const timer = window.setTimeout(() => void askKeyClashes(), 2500), runs = new Map<GameId, number>();
  const over = (game: GameId) => { window.clearTimeout(runs.get(game)); runs.delete(game); };
  const off = held(games.onNow(({ game, now }) => {
    if (!now?.menu) over(game);
    else if (!runs.has(game)) runs.set(game, window.setTimeout(() => void askKeyClashes(game), SURE_MS));
  }));
  const offState = held(games.onState((p) => over(p.game)));
  return () => { window.clearTimeout(timer); [...runs.keys()].forEach(over); off(); offState(); };
}
