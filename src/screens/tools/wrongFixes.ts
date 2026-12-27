// Mods an earlier gachamod fix got wrong (fixes.rs, "wrong"): the first check that finds them offers to take that fix back,
// once for each mod. After that their cards wait in Mods > Problems, with the same fix. Owner: FIXES area.
import type { GameId, ModHealthRow } from "../../lib/api";
import { viewFixes, fixMods, fixWarningsPref, onHealth } from "../../lib/fixes";
import { holdsNow, holdsPref } from "../../lib/holds";
import { t } from "../../lib/i18n";
import { oxford } from "../../lib/notes";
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
  const id = toast(t("An earlier gachamod fix went wrong in {mods}. Take that fix back?", { mods: oxford(rows.filter((r) => ids.includes(r.modId)).map((r) => r.name), 4) }), "info",
    { label: t("Take back"), run: async () => { dismissToast(id); await fixMods(game, ids, false); } }, viewFixes(game),
    { keep: true, onEnd: () => { open = false; void askedPref.set({ ...askedPref.get(), [game]: [...new Set([...asked, ...ids])] }); } });
}

onHealth((game, rows) => void offerTakeBack(game, rows));
