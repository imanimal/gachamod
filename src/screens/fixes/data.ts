// What Mods > Problems reads besides the check of the mods' files (modtools/problems.ts) and of game updates (lib/fixes.ts):
// the conflicts, the key clashes, the mods with the on-screen check and the history, each kept per game so coming back shows
// it at once. Also what is set aside there. Owner: FIXES area.
import { useCallback, useEffect, useMemo, useSyncExternalStore } from "react";
import { errorKind, errorText, fixes, modKeys, modtools, type ConflictGroup, type FixMade, type GameId, type KeyClash, type OnScreenMod } from "../../lib/api";
import { jsonPref } from "../../lib/prefs";
import { onApp } from "../../lib/store";
import { onKeysChanged } from "../../ui/KeyEditor";

interface Read<T> { list: T[] | null; error: string | null; loading: boolean }
const EMPTY = { list: null, error: null, loading: false };

/** One list per game. A read that fails keeps the last list and says why, so a failed check never reads as "nothing found".
 *  A command that isn't built yet gives an empty list. Asked again while it reads, one more read follows. */
function reader<T>(load: (game: GameId) => Promise<T[]>) {
  const all = new Map<GameId, Read<T>>();
  const again = new Set<GameId>();
  /** Games whose list is on screen. The others are read when somebody looks. */
  const shown = new Map<GameId, number>();
  const subs = new Set<() => void>();
  const sub = (f: () => void) => { subs.add(f); return () => { subs.delete(f); }; };
  const put = (game: GameId, r: Partial<Read<T>>) => { all.set(game, { ...(all.get(game) ?? EMPTY), ...r }); subs.forEach((f) => f()); };
  const read = async (game: GameId): Promise<void> => {
    if (all.get(game)?.loading) { again.add(game); return; }
    put(game, { loading: true });
    do {
      again.delete(game);
      try { put(game, { list: await load(game), error: null }); }
      catch (e) { put(game, errorKind(e) === "todo" ? { list: [], error: null } : { error: errorText(e) }); }
    } while (again.has(game));
    put(game, { loading: false });
  };
  return {
    read,
    /** What a click did shows at once; the read after it says the rest. */
    change: (game: GameId, f: (list: T[]) => T[]) => { const l = all.get(game)?.list; if (l) put(game, { list: f(l) }); },
    now: (game: GameId): T[] => all.get(game)?.list ?? [],
    shown: (game: GameId) => !!shown.get(game),
    /** What was read last, without reading it. */
    seen: (game: GameId): Read<T> => useSyncExternalStore(sub, () => all.get(game) ?? (EMPTY as Read<T>)),
    use: (game: GameId): Read<T> => {
      useEffect(() => {
        shown.set(game, (shown.get(game) ?? 0) + 1);
        void read(game);
        return () => { shown.set(game, (shown.get(game) ?? 1) - 1); };
      }, [game]);
      return useSyncExternalStore(sub, () => all.get(game) ?? (EMPTY as Read<T>));
    },
  };
}

export const conflictList = reader<ConflictGroup>((game) => modtools.conflicts(game));
export const clashList = reader<KeyClash>((game) => modKeys.clashes(game));
/** The mods whose toggles only work while their character is on screen. */
export const gatedList = reader<OnScreenMod>((game) => modKeys.onScreenMods(game));
export const madeStore = reader<FixMade>((game) => fixes.history(game));

// a change to a game's mods: what was read about them is read again, once things settle
const timers = new Map<string, number>();
const soon = (what: string, game: GameId, run: () => void) => { window.clearTimeout(timers.get(`${what}:${game}`)); timers.set(`${what}:${game}`, window.setTimeout(run, 350)); };
if (typeof window !== "undefined") {
  onApp((e) => {
    if (e.type !== "library-refresh") return;
    for (const [what, list] of [["conflicts", conflictList], ["made", madeStore]] as const) if (list.shown(e.game)) soon(what, e.game, () => void list.read(e.game));
  });
  onKeysChanged((game) => {
    for (const [what, list] of [["clashes", clashList], ["gated", gatedList], ["made", madeStore]] as const) if (list.shown(game)) soon(what, game, () => void list.read(game));
  });
}

// ── set aside ──

/** Key clashes the player ignores, by game (cards.ts clashKey). */
export const ignoredClashesPref = jsonPref<Record<string, string[]>>("keyClashes.ignored", {});
export function useIgnoredClashes(game: GameId): ReadonlySet<string> {
  const all = ignoredClashesPref.use();
  return useMemo(() => new Set(all[game] ?? []), [all, game]);
}

// ── fixes made together ──

/** The backups of each run over several mods, newest first, so History can undo the run as one also after a restart. */
export const runsPref = jsonPref<Record<string, string[][]>>("fixes.runs", {});
const RUNS = 40;
export async function noteRun(game: GameId, backups: string[]) {
  if (backups.length < 2) return;
  await runsPref.ready;
  await runsPref.set({ ...runsPref.get(), [game]: [backups, ...(runsPref.get()[game] ?? [])].slice(0, RUNS) });
}

/** Re-renders with the text, for a list whose words change with time ("2 min ago"). */
export function useMinute(): number {
  const sub = useCallback((f: () => void) => { const n = window.setInterval(f, 30_000); return () => window.clearInterval(n); }, []);
  return useSyncExternalStore(sub, () => Math.floor(Date.now() / 60_000));
}
