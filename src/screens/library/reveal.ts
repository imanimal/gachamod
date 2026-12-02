// Show in Mods: the mod's own list in Mods (its character's page, or its type's for a mod without one) with its card
// scrolled into the middle, focused and flashed, the way Windows' "Open file location" picks the file. The details
// close on the way, unless the Mods layout keeps them in a pane beside the list. A ModGrid that lists the mod takes
// the request, now or when it shows; a request nobody takes in a few seconds (a filter hides the card) is dropped.
// Owner: LIBRARY area.
import { useEffect, useRef } from "react";
import type { GameId, ModEntry } from "../../lib/api";
import { goIn, type Route } from "../../lib/store";
import { libKind } from "./kinds";

const KEEP_MS = 5000;
let want: { game: GameId; id: string; at: number } | null = null;
const takers = new Set<() => void>();

/** The page in Mods that lists `mod`. */
export function modsPlaceOf(mod: ModEntry): Route {
  return mod.character ? { view: "library", character: mod.character } : { view: "library", tab: "all", kind: libKind(mod) };
}

/** Whether `route` is a Mods list with `mod` on it: its own page, or All mods. */
export function listsMod(route: Route, mod: ModEntry): boolean {
  if (route.view !== "library") return false;
  if (route.character) return !route.tab && route.character.toLowerCase() === mod.character?.toLowerCase();
  if (route.tab !== "all") return false;
  return !route.kind || (!mod.character && route.kind === libKind(mod));
}

/** Go to `mod` in Mods (see above). `panes`: the Mods layout shows the details beside the list, so they stay open. */
export function showInMods(game: GameId, mod: ModEntry, panes: boolean) {
  want = { game, id: mod.id, at: performance.now() };
  goIn(game, { ...modsPlaceOf(mod), ...(panes ? { modId: mod.id } : {}) });
  for (const f of [...takers]) f();
}

/** Offers the waiting request for `game` to `take`, now, on each new one and whenever `key` changes (the list it
 *  draws). `take` returns true once it showed the card. */
export function useShowRequest(game: GameId, take: (id: string) => boolean, key: unknown) {
  const run = useRef(take);
  run.current = take;
  useEffect(() => {
    const f = () => {
      if (!want || want.game !== game) return;
      if (performance.now() - want.at > KEEP_MS) { want = null; return; }
      if (run.current(want.id)) want = null;
    };
    takers.add(f);
    f();
    return () => { takers.delete(f); };
  }, [game, key]);
}
