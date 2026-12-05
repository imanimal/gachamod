// Which other mod managers have mods gachamod can bring in, for the first-start offer. lib/bringIn.ts finds and brings
// them in; Settings > Mods, "Mods from other managers" does one at a time (screens/modtools/MovePanel.tsx).
import type { GameState } from "./api";
import { findAll, foundNames } from "./bringIn";

/** Names of the managers with mods or presets for any of these games (games with a Mods folder). Only reads. */
export async function findOtherManagers(list: GameState[]): Promise<string[]> {
  return foundNames(await findAll(list));
}
