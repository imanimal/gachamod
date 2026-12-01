// Broken mods no fix here will help (lib/fixes isDeadEnd): turn them off and wait for an update from their author
// (lib/holds), all at once, by hand from Fixes in Mods > Problems or by itself after each check when "fixes.autoMute"
// is on. The toast links to the Muted list, where Unmute turns a mod the mute turned off back on. Owner: FIXES area.
import { errorText, library, type GameId, type ModHealthRow } from "../../lib/api";
import { autoMutePref, fixWarningsPref, isDeadEnd, onHealth } from "../../lib/fixes";
import { holdMods, holdsNow, holdsPref, releaseMods, type Hold } from "../../lib/holds";
import { record } from "../../lib/history";
import { toast } from "../../ui/toast";
import { t, tn } from "../../lib/i18n";
import { publish, restoreStates } from "../library/data";
import { problemsPlace } from "../library/problemsPlace";

/** The Muted list under Fixes in Mods > Problems: "Mods › Problems › Muted". */
const mutedPlace = () => problemsPlace("fixes-muted", t("Muted"));

/** Turn these mods off and wait for an update to them, as one Undo step. */
export async function muteDeadEnds(game: GameId, rows: ModHealthRow[]) {
  if (!rows.length) return;
  const refs = rows.map((r) => ({ id: r.modId, name: r.name }));
  const offIds = rows.filter((r) => r.enabled).map((r) => r.modId);
  const before = new Map(rows.map((r) => [r.modId, r.enabled]));
  let changed: string[] = [];
  let held: Awaited<ReturnType<typeof holdMods>> = null;
  try {
    if (offIds.length) {
      const change = await library.setEnabled(game, offIds, false);
      publish(game, change);
      changed = change.changed.map((m) => m.id);
    }
    held = await holdMods(game, refs, "update", false, changed);
  } catch (e) { toast(errorText(e), true); return; }
  const one = rows.length === 1 ? rows[0]!.name : null;
  const label = changed.length
    ? (one ? t("Turned off and muted {mod}", { mod: one }) : tn(rows.length, "Turned off and muted {n} mod", "Turned off and muted {n} mods"))
    : (one ? t("Muted {mod}", { mod: one }) : tn(rows.length, "Muted {n} mod", "Muted {n} mods"));
  record({
    label,
    brief: one ? (changed.length ? t("Turned off and muted the mod") : t("Muted the mod")) : undefined,
    place: mutedPlace(),
    undo: async () => { if (changed.length) await restoreStates(game, before, changed); await held?.undo(); },
    redo: async () => { if (offIds.length) publish(game, await library.setEnabled(game, offIds, false)); await held?.redo(); },
  });
}

/** Unmute turns the mod back on too: the mute turned it off and it's still off. */
export const unmuteTurnsOn = (hold: Hold | undefined, r: ModHealthRow) => !!hold?.off && !r.enabled;

/** Unmute one mod: its warnings show again, and a mod the mute turned off goes back on, as one Undo step. */
export async function unmute(game: GameId, r: Pick<ModHealthRow, "modId" | "name">) {
  await holdsPref.ready;
  const ref = { id: r.modId, name: r.name };
  // the mod list itself says whether it's still off (the health rows can be a check behind)
  const all = holdsNow(game)[r.modId]?.off ? await library.list(game).catch(() => null) : null;
  if (!all || all.find((m) => m.id === r.modId)?.enabled !== false) { await releaseMods(game, [ref]); return; }
  const before = new Map(all.map((m) => [m.id, m.enabled]));
  let changed: string[] = [];
  let released: Awaited<ReturnType<typeof releaseMods>> = null;
  try {
    const change = await library.setEnabled(game, [r.modId], true);
    publish(game, change);
    changed = change.changed.map((m) => m.id);
    released = await releaseMods(game, [ref], false);
  } catch (e) { toast(errorText(e), true); return; }
  record({
    label: t("Turned on and unmuted {mod}", { mod: r.name }),
    brief: t("Turned on and unmuted the mod"),
    undo: async () => { await restoreStates(game, before, changed); await released?.undo(); },
    redo: async () => { publish(game, await library.setEnabled(game, [r.modId], true)); await released?.redo(); },
  });
}

// after each check, with "Always turn off and mute mods that need their author" on: dead ends found go off and quiet
// by themselves
const running = new Set<GameId>();
onHealth((game, rows) => {
  if (running.has(game)) return;
  void (async () => {
    await Promise.all([autoMutePref.ready, holdsPref.ready, fixWarningsPref.ready]);
    if (!autoMutePref.get() || !fixWarningsPref.get()) return;
    const held = holdsNow(game);
    const fresh = rows.filter((r) => isDeadEnd(r) && !held[r.modId]);
    if (!fresh.length) return;
    running.add(game);
    try { await muteDeadEnds(game, fresh); } finally { running.delete(game); }
  })();
});
