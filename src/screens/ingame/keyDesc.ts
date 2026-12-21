// The names a mod's GameBanana description gives its keys ("F6: Toggle jacket"), for the key lists (the Keys tab of
// the menu over the game, Settings > In game > Key list). Read once a day per mod and kept in the same store the key
// editor (ui/KeyEditor.tsx) uses, so a page read by one is there for the other. Owner: INGAME area.
import { useEffect, useState } from "react";
import type { KeyRow, ModKeyList } from "../../lib/api";
import { modPage } from "../../lib/gamebanana";
import { detectKeybinds, type DescKey } from "../../lib/keybinds";
import { sameKeys } from "../modtools/keyNames";

const TTL = 24 * 3600 * 1000;
const storeKey = (gbId: number) => `gm.desckeys.${gbId}`;

function cached(gbId: number): DescKey[] | null {
  try {
    const raw = localStorage.getItem(storeKey(gbId));
    if (!raw) return null;
    const v = JSON.parse(raw) as { at: number; keys: DescKey[] };
    return Date.now() - v.at < TTL && Array.isArray(v.keys) ? v.keys : null;
  } catch { return null; }
}

function keep(gbId: number, keys: DescKey[]) {
  try { localStorage.setItem(storeKey(gbId), JSON.stringify({ at: Date.now(), keys: keys.slice(0, 60) })); } catch { /* storage off */ }
}

// one read per mod per session, even when both lists ask
const reading = new Map<number, Promise<DescKey[]>>();
function read(gbId: number): Promise<DescKey[]> {
  const hit = cached(gbId);
  if (hit) return Promise.resolve(hit);
  let p = reading.get(gbId);
  if (!p) {
    p = modPage(gbId).then((page) => {
      const found = page ? detectKeybinds(page.descriptionHtml).keys : [];
      keep(gbId, found);
      return found;
    }).catch(() => [] as DescKey[]);
    reading.set(gbId, p);
  }
  return p;
}

/** What the description says a row's key does, when one of its keys is the row's. Trimmed to a line. */
export function descName(r: KeyRow, desc: DescKey[] | undefined): string | null {
  if (!desc?.length) return null;
  const mine = new Set([...r.keys, ...r.lines.map((l) => l.originalLabel ?? l.label)].map(sameKeys));
  for (const d of desc) {
    if (!d.action) continue;
    if (d.keys.split(" / ").some((k) => mine.has(sameKeys(k)))) return d.action.length > 70 ? `${d.action.slice(0, 68)}…` : d.action;
  }
  return null;
}

/** The descriptions' key names of these mods by mod id, filled in as each page is read (one at a time, so a long
 *  list doesn't ask GameBanana for every page at once). Mods from elsewhere have none. */
export function useDescKeys(mods: ModKeyList[]): Map<string, DescKey[]> {
  const [found, setFound] = useState<Map<string, DescKey[]>>(() => new Map());
  const ids = JSON.stringify(mods.filter((m) => m.gbId).map((m) => [m.modId, m.gbId]));
  useEffect(() => {
    let live = true;
    const want = JSON.parse(ids) as Array<[string, number]>;
    void (async () => {
      for (const [modId, gb] of want) {
        const keys = await read(gb);
        if (!live) return;
        if (keys.length) setFound((was) => (was.get(modId) === keys ? was : new Map(was).set(modId, keys)));
      }
    })();
    return () => { live = false; };
  }, [ids]);
  return found;
}
