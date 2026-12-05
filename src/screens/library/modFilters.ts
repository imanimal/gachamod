// The filters All mods (AllMods.tsx) and a character's or a type's screen (ModsScreen.tsx) share: the search,
// All/On/Off, Updates and Favourites, All mods' picks, the sort and grid or list, and the mods those leave. Their
// controls are in ModTools.tsx; this file holds no components, so a live reload swaps both sides together. Sort and grid
// or list are kept per game for good (localStorage "gm.lib.<game>"); the rest while Mods is open, so the roster and
// Back don't lose them. Owner: LIBRARY area (docs/spec.md, "Library").
import { useCallback, useDeferredValue, useEffect, useMemo, useState } from "react";
import type { GameId, ModEntry } from "../../lib/api";
import { consumeRoute, useRoute } from "../../lib/store";
import { useQueuedMods } from "../browse/cardQueue";
import { updateDue } from "./actions";
import { modMatches, searchWords } from "./data";
import { libKind, type LibKind } from "./kinds";
import { getUpdates } from "./menus";

export type Show = "all" | "on" | "off";
export type Flag = "updates" | "favourites";
export type Sort = "added" | "name" | "character" | "size";
interface Prefs { sort: Sort; view: "grid" | "list" }
const DEFAULT_PREFS: Prefs = { sort: "added", view: "grid" };

/** Names in order, ignoring case and accents, with numbers by value ("Skin 2" before "Skin 10"). One collator for
 *  every sort: localeCompare with options makes a new one each call. */
export const nameOrder = new Intl.Collator(undefined, { sensitivity: "base", numeric: true });
const byName = (a: ModEntry, b: ModEntry) => nameOrder.compare(a.name, b.name);

/** A pick in All mods' filter: "char:<name in lower case>" or "type:<kind>". */
export type Pick = string;
export const charPick = (name: string): Pick => `char:${name.toLowerCase()}`;
export const typePick = (kind: LibKind): Pick => `type:${kind}`;

interface Kept { search: string; show: Show; flag: Flag | null; picks: Pick[] }
const kept = new Map<GameId, Kept>();
/** Mods was left: the next visit starts on every mod. */
export const forgetFilters = () => kept.clear();

function loadPrefs(game: string): Prefs {
  try {
    const saved = JSON.parse(localStorage.getItem(`gm.lib.${game}`) ?? "{}") as Partial<Prefs>;
    return { sort: saved.sort ?? DEFAULT_PREFS.sort, view: saved.view ?? DEFAULT_PREFS.view };
  }
  catch { return DEFAULT_PREFS; }
}

/** The mods to list and the type of each one without a character. Every installed mod shows: "Mods for adults:
 *  hidden" only keeps them out of Browse, and here their pictures are blurred (ModCard). */
export function useVisible(mods: ModEntry[]) {
  const visible = mods;
  const kinds = useMemo(() => new Map(visible.filter((m) => !m.character).map((m) => [m.id, libKind(m)])), [visible]);
  return { visible, kinds };
}

/** Does a mod belong to one of the picks? No picks takes every mod. */
export function inPicks(m: ModEntry, picks: Pick[], kinds: Map<string, LibKind>): boolean {
  if (!picks.length) return true;
  const key = m.character ? charPick(m.character) : typePick(kinds.get(m.id) ?? libKind(m));
  return picks.includes(key);
}

/** The filters and what they leave of `base` (the mods of the group, or every mod for All mods). With `pickable`,
 *  All mods' picks narrow `base` first, and the counts follow them. */
export function useModsView(gid: GameId, base: ModEntry[], kinds: Map<string, LibKind>, pickable = false) {
  const route = useRoute();
  const [prefs, setPrefsState] = useState<Prefs>(() => loadPrefs(gid));
  useEffect(() => { setPrefsState(loadPrefs(gid)); }, [gid]);
  const setPrefs = useCallback((p: Partial<Prefs>) => {
    setPrefsState((old) => {
      const next = { ...old, ...p };
      try { localStorage.setItem(`gm.lib.${gid}`, JSON.stringify(next)); } catch { /* storage unavailable */ }
      return next;
    });
  }, [gid]);
  const [show, setShow] = useState<Show>(() => kept.get(gid)?.show ?? "all");
  const [flag, setFlag] = useState<Flag | null>(() => kept.get(gid)?.flag ?? null);
  const [search, setSearch] = useState(() => route.search ?? kept.get(gid)?.search ?? "");
  const [picks, setPicks] = useState<Pick[]>(() => kept.get(gid)?.picks ?? []);
  useEffect(() => { kept.set(gid, { search, show, flag, picks }); }, [gid, search, show, flag, picks]);
  // the box updates at once; the list follows when the typing lets it
  const dSearch = useDeferredValue(search);
  // a route's search fills the box once, and a route's filter turns on ({ view: "library", flag: "favourites" })
  useEffect(() => { if (route.search) { setSearch(route.search); consumeRoute(["search"]); } }, [route.search]);
  useEffect(() => {
    const f = route.flag;
    if (f === "updates" || f === "favourites") { setFlag(f); consumeRoute(["flag"]); }
  }, [route.flag]);

  const own = useMemo(() => (pickable && picks.length ? base.filter((m) => inPicks(m, picks, kinds)) : base), [base, pickable, picks, kinds]);
  // Updates and Favourites show while any mod of the group has one, not only the picked ones, so ticking characters in
  // All mods doesn't make them come and go and move the row
  const has = useMemo(() => ({ updates: base.some((m) => m.updateAvailable), favourites: base.some((m) => m.favorite) }), [base]);
  const counts = useMemo(() => ({
    on: own.filter((m) => m.enabled).length, off: own.filter((m) => !m.enabled).length,
    updates: own.filter((m) => m.updateAvailable).length, favourites: own.filter((m) => m.favorite).length,
  }), [own]);
  const shown = useMemo(() => {
    const words = searchWords(dSearch);
    const out = own.filter((m) => {
      if (show === "on" && !m.enabled) return false;
      if (show === "off" && m.enabled) return false;
      if (flag === "updates" && !m.updateAvailable) return false;
      if (flag === "favourites" && !m.favorite) return false;
      return modMatches(m, words);
    });
    out.sort(
      prefs.sort === "name" ? byName
      : prefs.sort === "character" ? (a, b) => (a.character ?? "￿").localeCompare(b.character ?? "￿") || byName(a, b)
      : prefs.sort === "size" ? (a, b) => b.sizeBytes - a.sizeBytes || byName(a, b)
      : (a, b) => b.installedAt - a.installedAt || byName(a, b));
    return out;
  }, [own, prefs.sort, show, flag, dSearch]);
  const filtersOn = show !== "all" || !!flag || !!search.trim() || (pickable && picks.length > 0);
  const clearFilters = () => { setSearch(""); setShow("all"); setFlag(null); if (pickable) setPicks([]); };

  // Updates: what the queue is already getting doesn't count again. Update all covers the rest, and once every one is
  // going the button says so and opens Downloads
  const queued = useQueuedMods(gid);
  const due = own.filter((m) => updateDue(m, queued));
  const going = own.filter((m) => m.updateAvailable && m.source && queued.has(m.source.modId)).length;
  const [updating, setUpdating] = useState(false);
  // how many of the mods asked about are done, for the fill on Update all
  const [updated, setUpdated] = useState<number | null>(null);
  const updateAll = async () => {
    setUpdating(true);
    try { await getUpdates(gid, due, (n, of) => setUpdated(n / of)); } finally { setUpdating(false); setUpdated(null); }
  };

  return { gid, prefs, setPrefs, show, setShow, flag, setFlag, search, setSearch, picks, setPicks, own, has, counts, shown, filtersOn, clearFilters, due, going, updating, updated, updateAll };
}
export type ModsView = ReturnType<typeof useModsView>;
