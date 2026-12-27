// Opens the question about the loader of mods with a program (CodeAsk.tsx) from anywhere, without loading it. Owner: LIBRARY area.
import type { GameId } from "../../lib/api";

let open: ((game: GameId) => void) | null = null;
export const onCodeAskOpen = (f: typeof open) => { open = f; };
/** Show it for the mods of a game that still wait for the loader. */
export const showCodeAsk = (game: GameId) => open?.(game);
