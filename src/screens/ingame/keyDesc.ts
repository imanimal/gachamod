// The names a mod's GameBanana description gives its keys ("F6: Toggle jacket"), for the key lists (the Keys tab of
// the menu over the game, Settings > In game > Key list). Read once a day per mod and kept in the same store the key
// editor (ui/KeyEditor.tsx) uses, so a page read by one is there for the other. The names found go to the backend
// too (keylist.rs set_names), so the key list the game draws says the same: whenever one of the lists reads them, and
// for the mods the drawn list shows when a game starts (installKeyNames). Owner: INGAME area.
import { useEffect, useRef, useState } from "react";
import { games, keyList, type GameId, type KeyRow, type ModKeyList } from "../../lib/api";
import { modPage } from "../../lib/gamebanana";
import { held } from "../../lib/tauri";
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

/** The names the description gives a mod's rows, by "ini|section" (keylist.rs `name_at`). Rows it doesn't name are
 *  left out. */
export function rowNames(m: Pick<ModKeyList, "rows">, desc: DescKey[]): Record<string, string> {
  const out: Record<string, string> = {};
  for (const r of m.rows) {
    const name = descName(r, desc);
    if (name) out[`${r.ini}|${r.section}`] = name;
  }
  return out;
}

// names on their way to the backend, by game, sent together a moment after the last one; and what was sent this run,
// by `${game}|${modId}`, so the same names go once
const pending = new Map<GameId, Record<string, Record<string, string>>>();
const sent = new Map<string, string>();
let flushTimer = 0;

/** Keep the names a description gives this mod's keys for the drawn key list. A description that names none of them
 *  (or couldn't be read) changes nothing. */
function keepNames(game: GameId, m: ModKeyList, desc: DescKey[]) {
  const names = rowNames(m, desc);
  if (!Object.keys(names).length) return;
  const at = `${game}|${m.modId}`;
  const json = JSON.stringify(names);
  if (sent.get(at) === json) return;
  sent.set(at, json);
  pending.set(game, { ...pending.get(game), [m.modId]: names });
  window.clearTimeout(flushTimer);
  flushTimer = window.setTimeout(() => {
    for (const [g, names] of pending) void keyList.names(g, names).catch(() => { /* the drawn list keeps the ini's names */ });
    pending.clear();
  }, 1500);
}

/** The descriptions' key names of these mods by mod id, filled in as each page is read (one at a time, so a long
 *  list doesn't ask GameBanana for every page at once). Mods from elsewhere have none. With `game`, the names also
 *  go to the key list the game draws. */
export function useDescKeys(mods: ModKeyList[], game?: GameId): Map<string, DescKey[]> {
  const [found, setFound] = useState<Map<string, DescKey[]>>(() => new Map());
  const ids = JSON.stringify(mods.filter((m) => m.gbId).map((m) => [m.modId, m.gbId]));
  const latest = useRef(mods);
  latest.current = mods;
  useEffect(() => {
    let live = true;
    const want = JSON.parse(ids) as Array<[string, number]>;
    void (async () => {
      for (const [modId, gb] of want) {
        const keys = await read(gb);
        if (!live) return;
        if (!keys.length) continue;
        setFound((was) => (was.get(modId) === keys ? was : new Map(was).set(modId, keys)));
        const m = latest.current.find((x) => x.modId === modId);
        if (game && m) keepNames(game, m, keys);
      }
    })();
    return () => { live = false; };
  }, [ids, game]);
  return found;
}

/** The pause between two descriptions read from GameBanana for the drawn list, so a game's start doesn't ask for a
 *  whole library at once. Pages read in the last day cost nothing. */
const SPACING = 400;

/** When a game starts, give the key list the game draws the names the descriptions give the keys of the mods it
 *  shows (live skins with keys that the key list lists and that came from GameBanana). It runs once per start, one
 *  page at a time. Returns the cleanup. */
export function installKeyNames(): () => void {
  let stopped = false;
  const busy = new Set<GameId>();
  const run = async (game: GameId) => {
    if (busy.has(game)) return;
    busy.add(game);
    try {
      const list = await keyList.get(game);
      if (!list.available || !list.settings.on) return;
      for (const m of list.mods) {
        if (stopped) return;
        if (!m.live || !m.listed || !m.gbId) continue;
        const fresh = !cached(m.gbId);
        const keys = await read(m.gbId);
        if (keys.length) keepNames(game, m, keys);
        if (fresh) await new Promise((res) => window.setTimeout(res, SPACING));
      }
    } catch { /* the drawn list keeps the ini's names */ } finally { busy.delete(game); }
  };
  const off = held(games.onState((p) => { if (p.running) void run(p.game); }));
  return () => { stopped = true; off(); };
}
