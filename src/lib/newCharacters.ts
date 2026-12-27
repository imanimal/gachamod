// Characters and outfits that came from GitHub after this version (crates/gacha-core/src/remote_characters.rs), for the two lists the
// window has a copy of its own of: the other names a search finds a character by (screens/library/charSearch.ts) and the official outfits
// (lib/outfits.ts). An entry takes the place of the built-in one of that name. Owner: LIBRARY area.
import { patches, type NewCharacters } from "./api";

let known: Record<string, NewCharacters> = {};
let turn = 0;

export const newCharacters = (game: string): NewCharacters | undefined => known[game];
/** Goes up when they change, for lists made from them. */
export const newCharactersTurn = () => turn;

export async function readNewCharacters(): Promise<void> {
  try { known = await patches.characters(); turn++; } catch (e) { console.warn("new characters:", e); }
}
