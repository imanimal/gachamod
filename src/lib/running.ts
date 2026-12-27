// What a running game has of the player's mods and of the skin menu, for everything that says so: the place under the run button
// (screens/home/RunLine.tsx), what a change needs before it shows (lib/reload.ts), and help with a mod that doesn't show. The core follows each
// run (gacha-core launch/loaded.rs) and is sure before it says a game has no mods. Owner: SYSTEM area.
import type { GameId, GameState } from "./api";
import { allGames, useGames } from "./store";

export interface Running {
  /** The mods that are on aren't in the game. "outside": it wasn't started here. "loader": it was, and its mod loader didn't start with it.
   *  "old": its loader doesn't know this version of the game yet. null: they are in it, none is on, the player wanted none, or it isn't known (yet). */
  without: "outside" | "loader" | "old" | null;
  /** The mods are seen to be in it. Not said yet in its first seconds. */
  modsIn: boolean;
  /** The key that opens the skin menu in it, where that works, and whether the player has opened that menu before. */
  menuKey: string | null;
  menuKnown: boolean;
  /** That key can't open it, since the game runs as administrator and gachamod doesn't. */
  menuBlocked: boolean;
  /** For the same reason gachamod can't press keys in the game, so it can't load changes for the player. */
  keysBlocked: boolean;
}

/** null while the game is closed. */
export function runningOf(g: GameState | null | undefined): Running | null {
  if (!g?.running) return null;
  const n = g.now;
  return { without: g.enabledCount > 0 ? n?.without ?? null : null, modsIn: !!n?.modsIn, menuKey: n?.menu ?? null, menuKnown: !!n?.menuKnown, menuBlocked: !!n?.menuBlocked, keysBlocked: !!n?.admin };
}
const find = (list: GameState[], id: GameId) => list.find((g) => g.id === id);
export const runningNow = (id: GameId): Running | null => runningOf(find(allGames(), id));
export const useRunning = (id: GameId): Running | null => runningOf(find(useGames(), id));
