// Where a library a mod needs comes from, for the button on a mod that lacks it (modtools.lint, a fix of kind "find"): with XXMI's
// package for the game, or from GameBanana, where the backend finds the file by what is in it (gacha-core libraries.rs). Each package was
// read on 2026-12-26. Owner: MODTOOLS area.
import type { GameId } from "../../lib/api";

// efmiv1: EFMI's own files, so a mod that misses them needs a newer EFMI
const IN_XXMI: Partial<Record<GameId, string[]>> = { gi: ["orfix", "texfx"], zzz: ["slotfix", "ttlib"], ef: ["efmiv1"] };

/** An update of XXMI has it. */
export const withXxmi = (game: GameId, name: string | null | undefined): boolean => !!IN_XXMI[game]?.includes((name ?? "").toLowerCase());
