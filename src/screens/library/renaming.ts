// Where a mod's Rename happens: in the open details' heading when they show that mod (ModDrawer), else on its card in
// the list (ModGrid), else in the rename dialog. Each place that can rename listens for RENAME_EVENT and takes it with
// preventDefault; the details listen in the capture phase, so they come first. A double-click on a card's name opens
// the details (its first click) and renames in their heading: in the pop-over layout the second click lands on the
// backdrop, so the details listen for that double-click themselves (nameClickedJustNow). Owner: LIBRARY area.
import type { GameId, ModEntry } from "../../lib/api";
import { askLib } from "./LibDialogs";

export const RENAME_EVENT = "gm-rename-mod";
export interface RenameRequest { game: GameId; id: string }

/** Rename `mod` where it shows (see above). */
export function startRename(game: GameId, mod: ModEntry) {
  const ev = new CustomEvent<RenameRequest>(RENAME_EVENT, { detail: { game, id: mod.id }, cancelable: true });
  if (window.dispatchEvent(ev)) askLib({ kind: "rename", game, mod });
}

let nameClick: { id: string; at: number } | null = null;

/** A card's name was clicked: a double-click that follows renames in the details. */
export function noteNameClick(id: string) { nameClick = { id, at: performance.now() }; }

/** Whether the last click was on `id`'s name on its card, a moment ago (a double-click's first click). */
export function nameClickedJustNow(id: string): boolean {
  return !!nameClick && nameClick.id === id && performance.now() - nameClick.at < 700;
}
