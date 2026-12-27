// Whether the first start is on screen, what it was told, and leaving it. Owner: SETTINGS/AI area.
import { useSyncExternalStore } from "react";
import { errorText, games as gamesApi, settings, type GameId } from "../../lib/api";
import { holdNeeds } from "../../lib/needs";
import { allGames, currentGame, currentRoute, go, onRoute, replaceRoute, setGame, setGames, type Route } from "../../lib/store";
import { startHints } from "../../shell/hints";
import { introSearch } from "../../shell/state";
import { toast } from "../../ui/toast";
import { fadeOut } from "./turn";

export interface FirstPage {
  /** The games picked in gachamod setup: they are the tiles, and which ones isn't asked again. */
  picked: GameId[];
  /** Opened from Settings by someone who has been here. */
  again: boolean;
}
let page: FirstPage | null = null;
const subs = new Set<() => void>();
const put = (p: FirstPage | null) => { page = p; holdNeeds(!!p); subs.forEach((f) => f()); };
export const useFirstPage = () => useSyncExternalStore((f) => { subs.add(f); return () => { subs.delete(f); }; }, () => page);
export const firstPage = () => page;

/** The page under it meanwhile, so that going anywhere, Home too, is a change (watchWays). */
const UNDER: Route = { view: "home", tab: "first" };
export function openFirst(p: Partial<FirstPage> = {}) {
  put({ picked: [], again: false, ...p });
  if (!p.again) replaceRoute(UNDER);
}

/** The first start is over: it never comes by itself again. */
export const markOnboarded = () => void settings.set("onboarded", "1").catch(() => {});

/** Leave it for a page of the app (none: the one it was opened from), in the game it wore. `show`: the found games it had
 *  ticked, which are in the sidebar from then on, set up or not. Resolves when the app stands there. */
export async function leaveFirst(game: GameId | null, to?: Route, show: GameId[] = []) {
  const p = page;
  if (!p || leaving) return;
  leaving = true;
  try { await fadeOut(() => away(p, game, to, show)); } finally { leaving = false; }
}
let leaving = false;
function away(p: FirstPage, game: GameId | null, to: Route | undefined, show: GameId[]) {
  put(null);
  markOnboarded();
  if (!p.again) { startHints(); introSearch(); }
  if (game && currentGame()?.id !== game) setGame(game);
  // the one it opens on first: once a game shows, one that doesn't can't stay open (store.ts setGames)
  const order = game && show.includes(game) ? [game, ...show.filter((id) => id !== game)] : show;
  void (async () => { for (const id of order) if (!allGames().find((g) => g.id === id)?.shown) setGames(await gamesApi.setShown(id, true)); })().catch((e) => toast(errorText(e), true));
  if (p.again) { if (to) go(to); } else replaceRoute(to ?? { view: "home" });
}

/** Any other way into the app (a key, a link, search) leaves the page for where it leads. `state`: the game it wears and the ticked ones. */
export function watchWays(state: () => [GameId | null, GameId[]]): () => void {
  let was = currentGame()?.id;
  const from = currentRoute();
  return onRoute(() => {
    const r = currentRoute(), now = currentGame()?.id;
    if (!page || r === from || r.tab === UNDER.tab) return;
    // only the game changed under it (gachamod setup's pick came late)
    if (now !== was && Object.keys(r).length === 1 && r.view === UNDER.view) { was = now; if (!page.again) replaceRoute(UNDER); return; }
    const [game, show] = state();
    void leaveFirst(now !== was ? null : game, r, show);
  });
}
