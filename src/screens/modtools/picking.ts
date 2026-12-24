// What clicks and keys do to the picked rows of the list in the share and import windows (PackPick.tsx), and which rows
// a search and a filter leave. Owner: MODTOOLS area.
import { between } from "../../ui/selectAll";
import type { GameId } from "../../lib/api";
import { placeMatcher, searchNames } from "../library/charSearch";

const byName = new Intl.Collator(undefined, { sensitivity: "base", numeric: true });

/** A mod in the list. `usable`: it can be picked (a mod the file only names can't come in). */
export interface PickMod { key: string; game: GameId; name: string; character: string | null; usable: boolean }
export type Item<T extends PickMod> =
  | { kind: "game"; id: string; game: GameId }
  /** `keys`: its mods that can be picked, of the ones shown. */
  | { kind: "char"; id: string; name: string | null; keys: string[] }
  | { kind: "mod"; id: string; mod: T };

/** The rows for these mods: by game, then by character with the ones without a character last. The order within a
 *  character is the file's. */
export function itemsOf<T extends PickMod>(mods: T[]): Item<T>[] {
  const games = new Map<GameId, Map<string, T[]>>();
  for (const m of mods) {
    const chars = games.get(m.game) ?? games.set(m.game, new Map()).get(m.game)!;
    const who = (m.character ?? "").toLowerCase();
    (chars.get(who) ?? chars.set(who, []).get(who)!).push(m);
  }
  const out: Item<T>[] = [];
  for (const [game, chars] of games) {
    if (games.size > 1) out.push({ kind: "game", id: `game ${game}`, game });
    const order = [...chars].sort(([a], [b]) => (a && b ? byName.compare(a, b) : a ? -1 : b ? 1 : 0));
    for (const [who, list] of order) {
      out.push({ kind: "char", id: `char ${game} ${who}`, name: list[0]!.character || null, keys: list.filter((m) => m.usable).map((m) => m.key) });
      for (const m of list) out.push({ kind: "mod", id: m.key, mod: m });
    }
  }
  return out;
}

/** The mods a search finds by their name or one of their character's names. */
export function found<T extends PickMod>(mods: T[], query: string): T[] {
  const fits = placeMatcher(query);
  return fits ? mods.filter((m) => fits([m.name, ...(m.character ? searchNames(m.game, m.character) : [])])) : mods;
}

/** `picked` with these on or off. */
export function put(picked: ReadonlySet<string>, keys: string[], on: boolean): Set<string> {
  const next = new Set(picked);
  for (const k of keys) if (on) next.add(k); else next.delete(k);
  return next;
}

/** A click on a row: the row flips, and with Shift every row from the last clicked one (`last`) gets the state it gets. */
export function clicked(picked: ReadonlySet<string>, shown: string[], key: string, last: string | null, shift: boolean): Set<string> {
  const run = shift ? between(shown, last, key) : [];
  return put(picked, run.length ? run : [key], !picked.has(key));
}

export const inverted = (picked: ReadonlySet<string>, keys: string[]) => put(put(picked, keys, true), keys.filter((k) => picked.has(k)), false);
