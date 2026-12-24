// Saved filter sets for Browse, per game: one click puts a whole set back (sort, type, category or character, search,
// Trending ...). Named after what they hold ("Ellen Joe, Outfits, Trending") and renamable. Kept in the
// window's storage; the filters themselves reset each visit. Owner: BROWSE area.
import { useSyncExternalStore } from "react";
import type { GameId } from "../../lib/api";
import { record } from "../../lib/history";
import { DEFAULTS, SORTS, getFilters, kindLabel, setFilters, sortLabel, type BrowseFilters, type BrowseWhere } from "./state";
import { t } from "../../lib/i18n";

export interface SavedFilter { id: string; name: string; f: BrowseFilters }

const key = (game: GameId) => `gm.browse.saved.${game}`;
const sets = new Map<GameId, SavedFilter[]>();
const subs = new Set<() => void>();

function read(game: GameId): SavedFilter[] {
  const hit = sets.get(game);
  if (hit) return hit;
  let list: SavedFilter[] = [];
  try {
    const raw = JSON.parse(localStorage.getItem(key(game)) ?? "[]") as unknown;
    if (Array.isArray(raw)) list = readSaved(raw);
  } catch { /* storage off or bad */ }
  sets.set(game, list);
  return list;
}
/** The saved sets as this version knows them. For you was a sort once and is a page of its own now: a set with it keeps
 *  its other filters, and goes when it has none or another set already holds the same. */
export function readSaved(raw: unknown[]): SavedFilter[] {
  const out: SavedFilter[] = [];
  for (const x of raw as Array<Partial<SavedFilter> | null>) {
    if (!x || typeof x.id !== "string" || typeof x.name !== "string" || !x.f || typeof x.f !== "object") continue;
    const sort = x.f.sort as string;
    const f: BrowseFilters = { ...DEFAULTS, ...x.f };
    if (sort !== "relevance" && !SORTS.some((s) => s.value === sort)) {
      f.sort = f.search ? "relevance" : DEFAULTS.sort;
      if (isPlain(f) || matching(out, f)) continue;
      // a name made from the filters named the sort last
      const end = `, ${t("For you")}`;
      out.push({ id: x.id, name: x.name === t("For you") ? describe(f) : x.name.endsWith(end) ? x.name.slice(0, -end.length) : x.name, f });
    } else out.push({ id: x.id, name: x.name, f });
  }
  return out;
}
function write(game: GameId, list: SavedFilter[]) {
  sets.set(game, list);
  try { localStorage.setItem(key(game), JSON.stringify(list)); } catch { /* storage full */ }
  subs.forEach((f) => f());
}
const subscribe = (f: () => void) => { subs.add(f); return () => { subs.delete(f); }; };
/** A game's saved sets, read once (for the search). */
export const savedFilters = (game: GameId) => read(game);
export const useSavedFilters = (game: GameId) => useSyncExternalStore(subscribe, () => read(game));

/** A name from what the filters hold: "Ellen Joe, Outfits, Trending". `full` names the sort even when it's the
 *  default one. */
export function describe(f: BrowseFilters, full = false): string {
  const parts = [
    f.search && `"${f.search}"`,
    f.character ?? f.category?.name,
    f.kind && kindLabel(f.kind),
    f.hq && t("Trending"),
    f.followed && t("Following"),
    f.hideInstalled && t("Not installed"),
    (full || f.sort !== DEFAULTS.sort) && f.sort !== "relevance" && sortLabel(f.sort),
  ].filter(Boolean) as string[];
  return parts.join(", ") || sortLabel(f.sort);
}

const same = (a: BrowseFilters, b: BrowseFilters) =>
  a.sort === b.sort && a.kind === b.kind && (a.category?.id ?? null) === (b.category?.id ?? null) && a.character === b.character
  && a.hq === b.hq && a.hideInstalled === b.hideInstalled && a.followed === b.followed && a.search.trim() === b.search.trim();

/** The saved set that matches the filters now, if any. */
export const matching = (list: SavedFilter[], f: BrowseFilters) => list.find((s) => same(s.f, f)) ?? null;

/** Nothing to save: the plain default view. */
export const isPlain = (f: BrowseFilters) =>
  f.sort === DEFAULTS.sort && !f.kind && !f.category && !f.character && !f.hq && !f.hideInstalled && !f.followed && !f.search.trim();

/** Save the game's filters now, with Undo. Returns the saved set (the existing one when they match one already).
 *  `say`: a toast with Undo, for a button that goes away once they're saved (the Saved list shows its new row). */
export function saveFilters(game: GameId, where: BrowseWhere, say = false): SavedFilter {
  const now = getFilters(game, where), f = { ...now, search: now.search.trim() };
  const list = read(game);
  const have = matching(list, f);
  if (have) return have;
  const s: SavedFilter = { id: `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`, name: describe(f), f };
  write(game, [...list, s]);
  record({ label: t("Saved the filters \"{name}\"", { name: s.name }), brief: t("Saved the filters"), undo: async () => write(game, read(game).filter((x) => x.id !== s.id)), redo: async () => write(game, [...read(game), s]) }, !say);
  return s;
}

/** Put a saved set back, all of it. */
export function applySaved(game: GameId, where: BrowseWhere, s: SavedFilter) { setFilters(game, { ...s.f }, where); }

export function renameSaved(game: GameId, id: string, name: string) {
  const list = read(game);
  const old = list.find((x) => x.id === id);
  const n = name.trim();
  if (!old || !n || n === old.name) return;
  const put = (v: string) => write(game, read(game).map((x) => (x.id === id ? { ...x, name: v } : x)));
  put(n);
  // the row shows the new name
  record({ label: t("Renamed saved filters to \"{name}\"", { name: n }), brief: t("Renamed the saved filters"), undo: async () => put(old.name), redo: async () => put(n) }, true);
}

export function removeSaved(game: GameId, id: string) {
  const list = read(game);
  const i = list.findIndex((x) => x.id === id);
  if (i < 0) return;
  const s = list[i]!;
  write(game, list.filter((x) => x.id !== id));
  record({
    label: t("Removed saved filters \"{name}\"", { name: s.name }),
    brief: t("Removed the saved filters"),
    undo: async () => { const now = read(game); write(game, [...now.slice(0, i), s, ...now.slice(i)]); },
    redo: async () => write(game, read(game).filter((x) => x.id !== id)),
  });
}
