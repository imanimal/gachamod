// Show in Mods: the mod's own list in Mods (its character's page on the tab for its outfit, or its type's for a mod
// without a character) with its card scrolled into the middle, focused and flashed, the way Windows' "Open file
// location" picks the file. The details close on the way, unless the Mods layout keeps them in a pane beside the list.
// A ModGrid that lists the mod takes the request, now or when it shows; a request nobody takes in a few seconds (a
// filter hides the card) is dropped. Every Show in Mods and View mod goes through here: Downloads, Browse's cards,
// details and menus, the mod's own details and menu, and toasts (lib/toastGo.ts). Owner: LIBRARY area.
import { useEffect, useRef } from "react";
import { library, type GameId, type ModEntry } from "../../lib/api";
import { USUAL_LOOK } from "../../lib/outfits";
import { goIn, type Route } from "../../lib/store";
import { layoutPick } from "../../lib/theme";
import { libKind } from "./kinds";

const KEEP_MS = 5000;
let want: { game: GameId; id: string; at: number } | null = null;
const takers = new Set<() => void>();

/** The page in Mods that lists `mod`: its character's, on the tab for its outfit (ModsScreen.tsx), or its type's. */
export function modsPlaceOf(mod: ModEntry): Route {
  return mod.character ? { view: "library", character: mod.character, outfit: mod.outfit && mod.outfit !== USUAL_LOOK ? mod.outfit : undefined }
    : { view: "library", tab: "all", kind: libKind(mod) };
}

/** Whether `route` is a Mods list with `mod` on it: its own page on its outfit's tab, or All mods. */
export function listsMod(route: Route, mod: ModEntry): boolean {
  if (route.view !== "library") return false;
  if (route.character) return !route.tab && route.character.toLowerCase() === mod.character?.toLowerCase() && (route.outfit || USUAL_LOOK) === (mod.outfit || USUAL_LOOK);
  if (route.tab !== "all") return false;
  return !route.kind || (!mod.character && route.kind === libKind(mod));
}

/** Go to `mod` in Mods (see above), switching to its game first. `details`: open its details there too (View mod);
 *  they open anyway when the Mods layout shows them in a pane beside the list. */
export function showInMods(game: GameId, mod: ModEntry, details = false) {
  want = { game, id: mod.id, at: performance.now() };
  goIn(game, { ...modsPlaceOf(mod), ...(details || layoutPick().format === "panes" ? { modId: mod.id } : {}) });
  for (const f of [...takers]) f();
}

/** `showInMods` for a mod known only by its id (a toast): reads it first. One that can't be read opens its details on
 *  their own, which say why. */
export async function showModIdInMods(game: GameId, id: string, details = false) {
  let mod: ModEntry | null = null;
  try { mod = await library.get(game, id); } catch { /* the details say what's wrong */ }
  if (mod) showInMods(game, mod, details); else goIn(game, { view: "library", modId: id });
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
