// What the player says about a fix that was made: "Works" or "Doesn't work", in History and in the mod's details. The backend keeps the
// answer and sends it on with the next counts (gacha-core votes.rs), so other players see for how many the fix worked. Owner: FIXES area.
import { errorText, fixes, type GameId } from "../../lib/api";
import { setFailed } from "../../lib/failedFixes";
import { reloadHealth } from "../../lib/fixes";
import { toast } from "../../ui/toast";
import { madeStore } from "./data";
import type { Made } from "./made";

/** Say a fix works or doesn't, or take that back (null). The buttons show it at once. A fix that no longer counts as failed here is offered
 *  like any other again (lib/failedFixes.ts). False when it couldn't be kept. */
export async function sayVote(game: GameId, m: Made, works: boolean | null): Promise<boolean> {
  const put = (vote: boolean | null) => madeStore.change(game, (l) => l.map((x) => (x.id === m.id ? { ...x, vote } : x)));
  put(works);
  try {
    await fixes.vote(game, m.id, works);
    if (works !== false && m.failed) { await setFailed(game, m.id, null); void reloadHealth(game, true); }
    return true;
  } catch (e) { put(m.vote ?? null); toast(errorText(e), true); return false; }
}
