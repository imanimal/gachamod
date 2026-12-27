// What is wrong with a game's mods, put together once: the cards of Mods > Problems (library/Problems.tsx), the number on Mods
// in the sidebar, the triangle on a mod's card and on a character's tile, a mod's details, and the marks in the menu over a game all go
// by it, so they never disagree. ProblemsNow.tsx keeps it for the window's game. Owner: FIXES area.
import { useMemo, useSyncExternalStore } from "react";
import type { ConflictGroup, GameId, KeyClash, ModEntry, Problem } from "../../lib/api";
import { isFailed, useFailed } from "../../lib/failedFixes";
import { fixWarningsPref, useHealthRows } from "../../lib/fixes";
import { loadsItself } from "../../lib/games";
import { useHolds } from "../../lib/holds";
import { isIgnored, useIgnored, useLint } from "../modtools/problems";
import { hasNew, useNewProblems } from "../modtools/toolsBadge";
import { clashKey, failedFile, notWorking, type Aside, type Card, type Cards, type Found, type ModCard } from "./cards";
import { useIgnoredClashes } from "./data";
import { marksOf, type Mark } from "./marks";

/** Everything the cards are built from. */
export function useFound(game: GameId, mods: readonly ModEntry[], conflicts: ConflictGroup[] | null, clashes: KeyClash[] | null) {
  const itself = loadsItself(game);
  const lint = useLint(game), health = useHealthRows(game), warn = fixWarningsPref.use(), holds = useHolds(game), ign = useIgnored(), noClash = useIgnoredClashes(game), failed = useFailed(game);
  const byId = useMemo(() => new Map(mods.map((m) => [m.id, m])), [mods]);
  const didntHelp = useMemo(() => failedFile((id, fix) => isFailed(failed, id, fix)), [failed]);
  const found = useMemo<Found>(() => ({ mods: byId, lint: lint ?? [], health: warn && !itself ? health ?? [] : [], conflicts: conflicts ?? [], clashes: itself ? [] : clashes ?? [] }), [byId, lint, warn, itself, health, conflicts, clashes]);
  const aside = useMemo<Aside>(() => ({ holds, file: (id: string, p: Problem) => isIgnored(ign, game, id, p), clash: (c) => noClash.has(clashKey(c)) }), [holds, ign, game, noClash]);
  return { found, aside, didntHelp, byId, lint, health, warn, failed };
}

interface Now { game: GameId | null; toFix: readonly Card[]; cards: ReadonlyMap<string, ModCard>; bad: ReadonlyMap<string, ModCard>; marks: ReadonlyMap<string, Mark> | null }
const NONE: ReadonlyMap<string, ModCard> = new Map();
const NO_CARDS: readonly Card[] = [];
let now: Now = { game: null, toFix: NO_CARDS, cards: NONE, bad: NONE, marks: null };
const subs = new Set<() => void>();
const sub = (f: () => void) => { subs.add(f); return () => { subs.delete(f); }; };

/** The current game's cards, nothing filtered. `ready`: every check has answered. */
export function foundNow(game: GameId, all: Cards, ready: boolean) {
  const mods = [...all.fix, ...all.none].filter((c): c is ModCard => c.type === "mod");
  now = { game, toFix: all.fix, cards: new Map(mods.map((c) => [c.modId, c])), bad: new Map(mods.filter(notWorking).map((c) => [c.modId, c])),
    // (what was known stays while something is checked again)
    marks: ready ? marksOf(all) : now.game === game ? now.marks : null };
  subs.forEach((f) => f());
}

const of = (game: GameId | null | undefined) => (game && now.game === game ? now : null);
/** The number on Mods, wherever it stands: how many cards are under To fix, and how many of them are new (red while there are any). */
export function useToFix(game: GameId | null | undefined): { left: number; fresh: number } {
  const cards = useSyncExternalStore(sub, () => of(game)?.toFix ?? NO_CARDS), keys = useNewProblems();
  return useMemo(() => ({ left: cards.length, fresh: cards.filter((c) => hasNew(c, keys)).length }), [cards, keys]);
}
/** The mods that don't work in the game, on or off, with their cards. */
export const useNotWorking = (game: GameId) => useSyncExternalStore(sub, () => of(game)?.bad ?? NONE);
/** What stands on each mod, null until every check has answered. */
export const useMarks = (game: GameId) => useSyncExternalStore(sub, () => of(game)?.marks ?? null);
/** One mod's card, when something about it isn't set aside. */
export const useCardOf = (game: GameId, modId: string) => useSyncExternalStore(sub, () => of(game)?.cards.get(modId));
/** The same, only for a mod that doesn't work. */
export const useTrouble = (game: GameId, modId: string) => useSyncExternalStore(sub, () => of(game)?.bad.get(modId));
