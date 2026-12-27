// Fixes the player said don't work on a mod ("Doesn't work" in Mods > Problems, History). The same fix is then offered as
// one to try again, never as a checked one: Fix all, Try all and the fixes that go in by themselves leave it out. A new
// version of the mod starts afresh. Owner: FIXES area.
import type { GameId, ModEntry } from "./api";
import { modMark } from "./holds";
import { jsonPref } from "./prefs";

export interface FailedFix {
  /** Its entry in the history (FixMade.id). */
  entry: number;
  modId: string;
  /** Which fix (fixKey in screens/fixes/made.ts, updateKey here). */
  fix: string;
  /** The mod's file, version and install time then. */
  mark: string;
  at: number;
  /** Told the developer. */
  sent?: boolean;
  /** The mod was updated since, so the fix counts like any other again. The history still says it. */
  over?: boolean;
}
export const failedPref = jsonPref<Record<string, FailedFix[]>>("fixes.failed", {});
const NONE: FailedFix[] = [];

export const failedNow = (game: GameId): FailedFix[] => failedPref.get()[game] ?? NONE;
export const useFailed = (game: GameId): FailedFix[] => failedPref.use()[game] ?? NONE;
export const isFailed = (list: readonly FailedFix[], modId: string, fix: string) => list.some((f) => !f.over && f.modId === modId && f.fix === fix);

/** A swap of outdated hashes, told from another one by how many it changes. */
export const updateKey = (swaps: number) => `hashes:${swaps}`;

/** Say a fix doesn't work, or take that back (null). Undoing it is the caller's. */
export async function setFailed(game: GameId, entry: number, fix: Omit<FailedFix, "entry" | "at"> | null) {
  await failedPref.ready;
  const rest = failedNow(game).filter((f) => f.entry !== entry);
  await failedPref.set({ ...failedPref.get(), [game]: fix ? [...rest, { ...fix, entry, at: Date.now() }] : rest });
}

/** Mods that changed since: their marks are over. */
export async function settleFailed(game: GameId, mods: ModEntry[]) {
  await failedPref.ready;
  const byId = new Map(mods.map((m) => [m.id, m]));
  const past = (f: FailedFix) => { const m = byId.get(f.modId); return !f.over && !!m && modMark(m) !== f.mark; };
  const list = failedNow(game);
  if (list.some(past)) await failedPref.set({ ...failedPref.get(), [game]: list.map((f) => (past(f) ? { ...f, over: true } : f)) });
}
