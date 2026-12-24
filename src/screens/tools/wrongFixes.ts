// Mods an earlier gachamod fix got wrong (fixes.rs, "wrong"): the first check that finds them offers to take that fix back,
// once for each mod. After that they wait under Fixes in Mods > Problems, with the same button. Owner: FIXES area.
import type { GameId, ModHealthRow } from "../../lib/api";
import { VIEW_FIXES, fixMods, fixWarningsPref, onHealth } from "../../lib/fixes";
import { holdsNow, holdsPref } from "../../lib/holds";
import { t, tn } from "../../lib/i18n";
import { jsonPref } from "../../lib/prefs";
import { dismissToast, toast } from "../../ui/toast";

/** The mods the offer was about already, per game. It counts once it was used, closed or has timed out. */
const askedPref = jsonPref<Record<string, string[]>>("fixes.wrongAsked", {});
let open = false;

export async function offerTakeBack(game: GameId, rows: ModHealthRow[]) {
  if (!rows.some((r) => r.wrong)) return;
  await Promise.all([askedPref.ready, holdsPref.ready, fixWarningsPref.ready]);
  const held = holdsNow(game), asked = askedPref.get()[game] ?? [];
  const ids = rows.filter((r) => r.wrong && !held[r.modId]).map((r) => r.modId);
  if (open || !fixWarningsPref.get() || !ids.some((id) => !asked.includes(id))) return;
  open = true;
  const id = toast(tn(ids.length, "An earlier gachamod fix went wrong in {n} mod. Take that fix back?", "An earlier gachamod fix went wrong in {n} mods. Take that fix back?"), "info",
    { label: t("Take back"), run: async () => { dismissToast(id); await fixMods(game, ids, false); } }, VIEW_FIXES,
    { keep: true, onEnd: () => { open = false; void askedPref.set({ ...askedPref.get(), [game]: [...new Set([...asked, ...ids])] }); } });
}

onHealth((game, rows) => void offerTakeBack(game, rows));
