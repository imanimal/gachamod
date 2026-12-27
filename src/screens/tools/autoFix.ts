// Known fixes for a game update go in by themselves, one Undo step and one toast for all of them, each time a check finds
// some (a game update, new hashes, an update of gachamod's own data). A mod that is installed gets its fixes on the way in
// instead (gacha-core fixes.rs `at_install`). Each fix is made once: after an Undo it stays undone, and its card in
// Mods > Problems still offers it. Left out: mods excluded from automatic fixes, mods set aside (lib/holds), and everything while the
// warnings are muted. Only in the app's own window, never in the menu over a game. Owner: FIXES area.
import type { GameId, ModHealthRow } from "../../lib/api";
import { fixMods, fixWarningsPref, onHealth } from "../../lib/fixes";
import { holdsNow, holdsPref } from "../../lib/holds";
import { jsonPref } from "../../lib/prefs";
import { isMenuWindow } from "../../lib/tauri";
import { excludedMods } from "../library/noAutoFix";

/** What was fixed by itself, per game and mod. */
const madePref = jsonPref<Record<string, Record<string, string>>>("fixes.autoMade", {});
const what = (r: ModHealthRow) => `${r.since ?? ""}:${r.swaps}:${r.reasons.length}`;

/** The rows that get their fix now. */
export const dueFixes = (rows: ModHealthRow[], made: Record<string, string>, held: Record<string, unknown>, excluded: ReadonlySet<string>) =>
  rows.filter((r) => r.auto && (r.status === "broken" || r.status === "partly") && !r.tried && !held[r.modId] && !excluded.has(r.modId) && made[r.modId] !== what(r));

const running = new Set<GameId>();
export async function fixKnown(game: GameId, rows: ModHealthRow[]) {
  if (running.has(game) || isMenuWindow() || !rows.some((r) => r.auto)) return;
  running.add(game);
  try {
    await Promise.all([madePref.ready, holdsPref.ready, fixWarningsPref.ready]);
    if (!fixWarningsPref.get()) return;
    const made = madePref.get()[game] ?? {};
    const due = dueFixes(rows, made, holdsNow(game), await excludedMods(game));
    if (!due.length) return;
    // noted first: whatever comes of it, the same fix isn't made twice by itself
    await madePref.set({ ...madePref.get(), [game]: { ...made, ...Object.fromEntries(due.map((r) => [r.modId, what(r)])) } });
    await fixMods(game, due.map((r) => r.modId), false);
  } catch { /* the cards in Mods > Problems still offer it */ } finally { running.delete(game); }
}
onHealth((game, rows) => { void fixKnown(game, rows); });
