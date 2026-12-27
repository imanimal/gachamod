// Broken mods no fix here will help (lib/fixes isDeadEnd): turn them off and wait for an update from their author
// (lib/holds), all at once, by hand from No fix in Mods > Problems or by itself after each check when "fixes.autoMute"
// is on. The toast links to Ignored, where Show again turns a mod this turned off back on. Owner: FIXES area.
import { errorText, library, type GameId, type ModHealthRow } from "../../lib/api";
import { autoMutePref, fixWarningsPref, isDeadEnd, onHealth } from "../../lib/fixes";
import { holdMods, holdsNow, holdsPref, releaseMods } from "../../lib/holds";
import { record } from "../../lib/history";
import { toast } from "../../ui/toast";
import { t, tn } from "../../lib/i18n";
import { flips, publish } from "../library/data";
import { problemsPlace } from "../library/problemsPlace";

/** Where they wait: "Mods › Problems › Ignored". */
const mutedPlace = () => problemsPlace("ignored", t("Ignored"));

/** Turn these mods off and wait for an update to them, as one Undo step. */
export async function muteDeadEnds(game: GameId, rows: Array<Pick<ModHealthRow, "modId" | "name" | "enabled">>) {
  if (!rows.length) return;
  const refs = rows.map((r) => ({ id: r.modId, name: r.name }));
  const offIds = rows.filter((r) => r.enabled).map((r) => r.modId);
  let changed: string[] = [];
  let off: ReturnType<typeof flips> | null = null;
  let held: Awaited<ReturnType<typeof holdMods>> = null;
  try {
    if (offIds.length) {
      const change = await library.setEnabled(game, offIds, false);
      publish(game, change);
      changed = change.changed.map((m) => m.id);
      off = flips(game, change);
    }
    held = await holdMods(game, refs, "update", false, changed);
  } catch (e) { toast(errorText(e), true); return; }
  const one = rows.length === 1 ? rows[0]!.name : null;
  const label = changed.length
    ? (one ? t("Turned off {mod} until it gets an update", { mod: one }) : tn(rows.length, "Turned off {n} mod until it gets an update", "Turned off {n} mods until they get an update"))
    : (one ? t("Hid {mod} until it gets an update", { mod: one }) : tn(rows.length, "Hid {n} mod until it gets an update", "Hid {n} mods until they get an update"));
  record({
    label,
    brief: one ? (changed.length ? t("Turned off the mod until it gets an update") : t("Hid the mod until it gets an update")) : undefined,
    place: mutedPlace(),
    undo: async () => { await off?.undo(); await held?.undo(); },
    redo: async () => { await off?.redo(); await held?.redo(); },
  });
}

/** Unmute one mod: its warnings show again, and a mod the mute turned off goes back on, as one Undo step. */
export async function unmute(game: GameId, r: Pick<ModHealthRow, "modId" | "name">) {
  await holdsPref.ready;
  const ref = { id: r.modId, name: r.name };
  // the mod list itself says whether it's still off (the health rows can be a check behind)
  const all = holdsNow(game)[r.modId]?.off ? await library.list(game).catch(() => null) : null;
  if (!all || all.find((m) => m.id === r.modId)?.enabled !== false) { await releaseMods(game, [ref]); return; }
  let on: ReturnType<typeof flips>;
  let released: Awaited<ReturnType<typeof releaseMods>> = null;
  try {
    const change = await library.setEnabled(game, [r.modId], true);
    publish(game, change);
    on = flips(game, change);
    released = await releaseMods(game, [ref], false);
  } catch (e) { toast(errorText(e), true); return; }
  record({
    label: t("Turned on and unmuted {mod}", { mod: r.name }),
    brief: t("Turned on and unmuted the mod"),
    undo: async () => { await on.undo(); await released?.undo(); },
    redo: async () => { await on.redo(); await released?.redo(); },
  });
}

// after each check, with "Always turn off mods that need their author" on: dead ends found go off and quiet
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
