// What gachamod learns without an update of its own: which hashes and models a game update changed, which fixes turned out bad and are
// off, new characters, and games that came out. The backend reads the files from GitHub (crates/gacha-core/src/patches.rs) and says what is
// news. It's asked when the app starts, every 2 hours while no game runs, and at once after a game was updated, while Settings, Online
// lookups, "Game data" is on, and by hand on the Fixes screen (`checkForNewFixes`). Most of the time GitHub answers that nothing changed.
// Without a network nothing happens: what was read last stays. Owner: skeleton.
import { useSyncExternalStore } from "react";
import { games as gamesApi, patches as patchesApi, type GameId } from "./api";
import { checkHealth, recheckHealth } from "./fixes";
import { readNewCharacters } from "./newCharacters";
import { onlineGameDataPref } from "./prefs";
import { scanMods, scannedAt } from "./scan";
import { allGames, emitApp, setGames } from "./store";
import { held } from "./tauri";

/** "new": gachamod knows more than before. "offline": GitHub didn't answer, or not for every file. */
export type Look = "new" | "same" | "offline";

/** How often the backend is asked whether it's time. It looks at the games' files then, and at GitHub only when it is. */
const TICK = 10 * 60_000;

let running: { by: boolean; done: Promise<Look> } | null = null;
let state: { checking: boolean; at: number | null; offline: boolean } = { checking: false, at: null, offline: false };
const subs = new Set<() => void>();
const put = (now: Partial<typeof state>) => { state = { ...state, ...now }; subs.forEach((f) => f()); };
const subscribe = (f: () => void) => { subs.add(f); return () => { subs.delete(f); }; };

/** For "Checked 5 minutes ago" beside the button. `checking`: somebody asked and the answer isn't there yet. `at`: when GitHub last
 *  answered (unix seconds), null: not known yet. `offline`: it didn't, the last time it was asked. */
export const usePatches = () => useSyncExternalStore(subscribe, () => state);

async function ask(force: boolean): Promise<Look> {
  try {
    const n = await patchesApi.refresh(force);
    put({ at: n.at, offline: n.offline });
    if (n.list) setGames(n.list);
    if (n.characters) {
      await readNewCharacters();
      // whose mod it is was decided when the folder was read
      for (const g of allGames()) if (scannedAt(g.id)) void scanMods(g.id).then(() => emitApp({ type: "library-refresh", game: g.id })).catch(() => {});
    }
    // (what players said about a fix is no new fix: it only stands beside the old ones)
    if (n.fixes || n.characters || n.votes) recheckHealth();
    return n.fixes || n.characters || n.games ? "new" : n.offline ? "offline" : "same";
  } catch (e) {
    console.warn("patches:", e);
    put({ offline: true });
    return "offline";
  }
}

/** Look for news. `force`: also when the last look was a moment ago. */
export async function refreshPatches(force = false): Promise<Look> {
  // a look that runs by itself may find that it isn't time yet, so somebody who asks gets one of their own after it
  while (running) { if (running.by || !force) return running.done; await running.done; }
  const done = ask(force);
  running = { by: force, done };
  if (force) put({ checking: true });
  try { return await done; } finally { running = null; if (force) put({ checking: false }); }
}

/** The button on the Fixes screen: ask GitHub now, whatever the switch in Settings says, then check the game's mods with what it
 *  answered. Resolves when both are done. */
export async function checkForNewFixes(game: GameId): Promise<Look> {
  const look = await refreshPatches(true);
  await checkHealth(game);
  return look;
}

/** From the start of the app on. */
export function watchPatches(): () => void {
  const look = () => { void onlineGameDataPref.ready.then(() => { if (onlineGameDataPref.get()) return refreshPatches(); }); };
  void readNewCharacters();
  look();
  // not in the middle of a game: news can fix mods by itself, and those are the ones on screen
  const timer = window.setInterval(() => { if (!allGames().some((g) => g.running)) look(); }, TICK);
  // a game that was updated starts for the first time, or the one that was played is over
  const off = held(gamesApi.onState(look));
  return () => { clearInterval(timer); off(); };
}
