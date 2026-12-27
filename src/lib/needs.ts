// What a press still needs before it can do its thing, asked in one place: Play and Install in a game without its mod
// loader or its folder get one small sheet (shell/NeedSheet.tsx) that sets up exactly that, and then the press goes on
// by itself. Nothing here opens on its own. Owner: SHELL area.
import { useSyncExternalStore } from "react";
import { queue, type GameId, type GameState, type QueueItem } from "./api";
import { loadsItself } from "./games";
import { jsonPref } from "./prefs";
import { canInstallLoader, hasMods, settingUp } from "./setup";
import { allGames } from "./store";

/** What a game lacks before mods work in it. `loader`: XXMI can give it one. `game`: gachamod doesn't know where it is.
 *  `own`: a loader XXMI doesn't have. `gone`: its Mods folder was there and isn't now. */
export type Lack = "loader" | "game" | "own" | "gone";
/** `open`: a .gmod file for the game. */
export type Place = "play" | "install" | "open";

export function lackOf(g: GameState): Lack | null {
  if (hasMods(g)) return null;
  if (g.modsDir && !canInstallLoader(g)) return "gone";
  if (canInstallLoader(g)) return "loader";
  return g.gameDir && !loadsItself(g) ? "own" : "game";
}

export interface Need {
  game: GameId;
  place: Place;
  /** What was pressed, once the game has what it lacked. */
  then: (g: GameState) => void;
  /** Play without mods, where the game can start without them. */
  without?: () => void;
}

let need: Need | null = null;
const subs = new Set<() => void>();
const put = (n: Need | null) => { need = n; subs.forEach((f) => f()); };
export const useNeed = () => useSyncExternalStore((f) => { subs.add(f); return () => { subs.delete(f); }; }, () => need);
/** A press that needs something: shows the sheet. */
export const ask = (n: Need) => put(n);
export const closeNeed = () => put(null);
/** The game the sheet is open for. */
export const askedFor = () => need?.game;
let busy = false;
/** The first start is on screen: it offers all of this itself. */
export const holdNeeds = (on: boolean) => { busy = on; };

// ── a "no" stays ──

/** The places that got a no, as "gi|install": the sheet stays away there until the player asks for it again. */
const noPref = jsonPref<string[]>("needs.no", []);
const key = (game: GameId, place: Place) => `${game}|${place}`;
export const saidNo = (game: GameId, place: Place) => noPref.get().includes(key(game, place));
export const useSaidNo = (game: GameId, place: Place) => noPref.use().includes(key(game, place));
export function sayNo(game: GameId, place: Place) {
  if (!saidNo(game, place)) void noPref.set([...noPref.get(), key(game, place)]).catch(() => {});
}
export function forgetNo(game: GameId, place?: Place) {
  const left = noPref.get().filter((k) => (place ? k !== key(game, place) : !k.startsWith(`${game}|`)));
  if (left.length !== noPref.get().length) void noPref.set(left).catch(() => {});
}

// ── downloads that wait for their game ──

/** A download that is here, kept for a game that had nowhere to put it (the core says so when it gets to install it). */
export const isKept = (i: QueueItem) => i.state === "failed" && /has no (mod loader|Mods) folder/.test(i.message);

/** What a game that isn't set up has on its way or kept, the newest first. */
export const waitsFor = (items: readonly QueueItem[], game: GameId) =>
  items.filter((i) => i.req.game === game && (isKept(i) || i.state === "waiting" || i.state === "downloading" || i.state === "installing")).sort((a, b) => b.id - a.id);
/** Rows whose mod was said to be kept when the sheet closed: the message at the end of the download would say it again. */
const told = new Set<number>();
export const tellKept = (items: readonly QueueItem[]) => items.forEach((i) => { if (!isKept(i)) told.add(i.id); });
export const wasTold = (id: number) => told.delete(id);

/** Install what was kept for the games that can take it now. */
export async function installKept() {
  const ready = new Set(allGames().filter(hasMods).map((g) => g.id));
  if (!ready.size) return;
  const { items } = await queue.get();
  const ids = items.filter((i) => ready.has(i.req.game) && isKept(i)).map((i) => i.id);
  if (ids.length) await queue.retryMany(ids);
}

/** The sheet was just open for this game's mods: when one of them holds several, the question which to install opens by
 *  itself then (OnlineOverlays), since the player stands there waiting for it. */
let picking: { game: GameId; until: number } | null = null;
export const pickNext = (game: GameId) => { picking = { game, until: Date.now() + 30_000 }; };
export const picksNow = (game: GameId) => picking?.game === game && Date.now() < picking.until;

/** Before a mod is queued: the row that is kept already, when its game still can't take it. Its button was pressed again,
 *  so the sheet offers what is missing again, whatever was said before. */
export async function keptAlready(game: GameId, modId: number): Promise<QueueItem | null> {
  const g = allGames().find((x) => x.id === game);
  if (!g || !lackOf(g)) return null;
  const row = (await queue.get()).items.find((i) => i.req.game === game && i.req.gbModId === modId && isKept(i)) ?? null;
  if (row) askToInstall(game);
  return row;
}
/** A mod was queued: when its game can't take it yet, the sheet offers what is missing while the download goes on. After
 *  a no the next mods are just kept. The row installs by itself once the game is ready (App.tsx). */
export function queuedFor(game: GameId) {
  const g = allGames().find((x) => x.id === game);
  if (g && lackOf(g) && !need && !busy && !settingUp() && !saidNo(game, "install")) askToInstall(game);
}
/** The sheet for a game's mods. */
export const askToInstall = (game: GameId) => ask({ game, place: "install", then: () => {} });
