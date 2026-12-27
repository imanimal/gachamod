// Where a library a mod needs comes from, for the button on a mod that lacks it (modtools.lint, a fix of kind "find"): its
// own page on GameBanana for that game, or XXMI's package for the game, which brings it along. Each page was opened and each
// package read on 2026-12-26. Owner: MODTOOLS area.
import type { GameId } from "../../lib/api";

const PAGES: Record<string, Partial<Record<GameId, number>>> = {
  // caverabbit's RabbitFX is another file in every game
  rabbitfx: { zzz: 531649, hsr: 608041, ww: 527815, ef: 651557 },
};
const IN_XXMI: Partial<Record<GameId, string[]>> = { gi: ["orfix", "texfx"], zzz: ["slotfix", "ttlib"] };

/** `page`: the GameBanana mod to get; "xxmi": an update of XXMI has it; null: only the mod's own page can say. */
export function libraryFrom(game: GameId, name: string | null | undefined): { page: number } | "xxmi" | null {
  const key = (name ?? "").toLowerCase(), page = PAGES[key]?.[game];
  return page ? { page } : IN_XXMI[game]?.includes(key) ? "xxmi" : null;
}
