// Where a character's mods are on the disk. Owner: LIBRARY area.
import type { ModEntry } from "../../lib/api";

/** The folder that holds a character's mods and nobody else's: the one with most of them, the widest when several hold the same. The
 *  folder of their first mod when they lie among other characters' mods. Null when they have none. `mods`: all of the game's. */
export function characterFolder(mods: ModEntry[], name: string): string | null {
  const who = name.toLowerCase(), held = new Map<string, { path: string; n: number; others: boolean }>();
  let first: string | null = null;
  for (const m of mods) {
    const own = m.character?.toLowerCase() === who, parts = m.relPath.split("/"), at = m.path.replace(/[\\/]+/g, "\\").split("\\");
    // the folders above the mod, up to Mods itself, which counts as everybody's
    for (let up = 1; up < parts.length; up++) {
      const path = at.slice(0, -up).join("\\"), key = path.toLowerCase(), was = held.get(key) ?? { path, n: 0, others: false };
      held.set(key, { path, n: was.n + (own ? 1 : 0), others: was.others || !own });
    }
    if (own) first ??= at.slice(0, -1).join("\\");
  }
  const best = [...held.values()].filter((f) => f.n && !f.others).sort((a, b) => b.n - a.n || a.path.length - b.path.length)[0];
  return best?.path ?? first;
}
