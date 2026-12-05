// Mods the player excluded from automatic fixes (the switch in a mod's details), per game, so the Fix all buttons
// count without them and their runs leave them out. Read from the library once, then kept in step by every published
// change (the switch goes through actions.ts patchMods, Undo too). Owner: LIBRARY area.
import { useEffect, useSyncExternalStore } from "react";
import { library, type GameId, type ModEntry } from "../../lib/api";
import { onPublish } from "./data";

const NONE: ReadonlySet<string> = new Set();
const sets = new Map<GameId, ReadonlySet<string>>();
const subs = new Set<() => void>();
const subscribe = (f: () => void) => { subs.add(f); return () => { subs.delete(f); }; };
const put = (game: GameId, s: ReadonlySet<string>) => { sets.set(game, s); subs.forEach((f) => f()); };
const idsOf = (mods: ModEntry[]) => new Set(mods.filter((m) => m.noAutoFix).map((m) => m.id));

/** The excluded mods of a game, read from the library now: a run goes by this, never by an old list. */
export async function excludedMods(game: GameId): Promise<ReadonlySet<string>> {
  const s = idsOf(await library.list(game));
  put(game, s);
  return s;
}

onPublish((game, change) => {
  const was = sets.get(game);
  if (!was) return;
  const s = new Set(was);
  for (const m of change.changed) { if (m.noAutoFix) s.add(m.id); else s.delete(m.id); }
  for (const id of change.removed) s.delete(id);
  if (s.size !== was.size || [...s].some((id) => !was.has(id))) put(game, s);
});

/** The excluded mods of a game, for a count on screen. Empty until the library is read. */
export function useExcluded(game: GameId | null | undefined): ReadonlySet<string> {
  const s = useSyncExternalStore(subscribe, () => (game ? sets.get(game) ?? NONE : NONE));
  useEffect(() => { if (game && !sets.has(game)) excludedMods(game).catch(() => {}); }, [game]);
  return s;
}
