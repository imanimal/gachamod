// Browse's first page with no filters on. The last one is kept between starts (lib/gamebanana.ts keptFront), so Browse draws it in its
// first frame while GameBanana is asked again. A start asks by itself, and so does coming back to the window, since gachamod stays in the
// tray for days (lib/warmup.ts): the newest is mostly there before Browse opens. Owner: BROWSE area.
import { FRONT_PER, keepFront, keptFront, listMods, type GbCard } from "../../lib/gamebanana";
import type { GameId } from "../../lib/api";
import { background } from "../../lib/clickWait";
import { allGames } from "../../lib/store";
import { DEFAULTS } from "./state";

/** Whether a listing is that page. */
export const isFront = (q: { sort: string; kind: unknown; categoryId: number | null; other: unknown; search: string; hq: boolean; followed: unknown }): boolean =>
  q.sort === DEFAULTS.sort && !q.kind && !q.categoryId && !q.other && !q.search.trim() && !q.hq && !q.followed;

/** The new page without moving a card of the old one: what is on screen stays where it is, as GameBanana has it now, and the mods that
 *  weren't on it come after. */
export function inPlace(old: readonly GbCard[], now: readonly GbCard[]): GbCard[] {
  const fresh = new Map(now.map((c) => [c.id, c])), had = new Set(old.map((c) => c.id));
  return [...old.map((c) => fresh.get(c.id) ?? c), ...now.filter((c) => !had.has(c.id))];
}

/** As long as GameBanana's answers are kept (lib/gamebanana.ts). */
const FRESH_MS = 5 * 60_000;
const readAt = new Map<GameId, number>();
/** Read a game's first page in the background, unless that was a moment ago. */
export async function warmFront(game: GameId): Promise<void> {
  const gbId = allGames().find((g) => g.id === game)?.gamebananaId;
  if (!gbId || Date.now() - (readAt.get(game) ?? 0) < FRESH_MS) return;
  const { items } = await background(() => listMods({ gbGameId: gbId, page: 1, perPage: FRONT_PER, sort: DEFAULTS.sort }));
  readAt.set(game, Date.now());
  keepFront(gbId, { items, pinned: keptFront(gbId)?.pinned ?? [] });
}
