// Reads of each game's Mods folder: one at a time per game (asking again while one runs joins it), and when the last
// one finished, so a screen or the startup warm-up skips a read that just happened. Owner: LIBRARY area.
import { useSyncExternalStore } from "react";
import { HOLD, joins } from "./activity";
import { library, type GameId, type ModEntry } from "./api";
import { t } from "./i18n";
import { openingOver, splashOver } from "../splash/splash";

/** How long a finished read counts as fresh. */
export const SCAN_AGE = 30_000;

const scans = new Map<GameId, Promise<ModEntry[]>>();
const lastScan = new Map<GameId, number>();
const subs = new Set<() => void>();
const changed = () => subs.forEach((f) => f());
const onScans = (f: () => void) => { subs.add(f); return () => { subs.delete(f); }; };

/** Whether a game's Mods folder is being read now. */
export const scanningMods = (game: GameId | null | undefined) => !!game && scans.has(game);
export const useScanning = (game: GameId | null | undefined) => useSyncExternalStore(onScans, () => scanningMods(game));

/** When a read of the game's Mods folder last finished this session, if one did. */
export const scannedAt = (game: GameId): number | undefined => lastScan.get(game);
/** A read finished within SCAN_AGE. */
export const scanFresh = (game: GameId) => Date.now() - (lastScan.get(game) ?? 0) < SCAN_AGE;

const startedBy = new Map<GameId, string>();
/** Who started the read running now ("warmup" for the startup read), if a read runs and said. */
export const scanStartedBy = (game: GameId): string | undefined => (scans.has(game) ? startedBy.get(game) : undefined);

/** Read a game's Mods folder again, or wait for the read already running. */
export function scanMods(game: GameId, by?: string): Promise<ModEntry[]> {
  const running = scans.get(game);
  if (running) return joins(running, { what: t("Reading the Mods folder"), hold: HOLD.disk, cmd: "library_scan" });
  // the first read of a start waits for the opening, which needs every frame
  const p = (openingOver() ? library.scan(game) : splashOver.then(() => library.scan(game)))
    .then((l) => { lastScan.set(game, Date.now()); return l; })
    .finally(() => { scans.delete(game); startedBy.delete(game); changed(); });
  scans.set(game, p);
  if (by) startedBy.set(game, by);
  changed();
  return p;
}
