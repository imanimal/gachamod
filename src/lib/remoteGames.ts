// The remote game data: curated/games.json on GitHub, read by the backend (crates/gacha-core/src/remote_games.rs). It
// fills in a game's GameBanana page and mod loader without a release, so Petit Planet can get them the day they exist.
// Read when the app starts, at most every 6 hours, while Settings, Online lookups, "Game data" is on. With the hashes a
// game update changed (curated/fixes.json, crates/gacha-core/src/fixes/remote.rs), so mods it broke are found without a
// release. Owner: skeleton.
import { fixes as fixesApi, games as gamesApi } from "./api";
import { recheckHealth } from "./fixes";
import { onlineGameDataPref } from "./prefs";
import { setGames } from "./store";

const KEY = "gm.gamedata.at";
const EVERY = 6 * 3_600_000;

export async function refreshGameData(force = false): Promise<void> {
  await onlineGameDataPref.ready;
  if (!onlineGameDataPref.get()) return;
  let at = 0;
  try { at = Number(localStorage.getItem(KEY)) || 0; } catch { /* storage off */ }
  if (!force && Date.now() - at < EVERY) return;
  try {
    setGames(await gamesApi.remoteRefresh());
    try { localStorage.setItem(KEY, String(Date.now())); } catch { /* storage off */ }
  } catch (e) {
    console.warn("game data:", e);
  }
  try {
    if (await fixesApi.remoteRefresh()) recheckHealth();
  } catch (e) {
    console.warn("new hashes:", e);
  }
}
