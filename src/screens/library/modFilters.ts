// The filters All mods (AllMods.tsx) and a character's or a type's screen (ModsScreen.tsx) share: the search,
// All/On/Off, Updates and Favourites, All mods' picks, the sort and grid or list, and the mods those leave. Their
// controls are in ModTools.tsx; this file holds no components, so a live reload swaps both sides together. Sort and grid
// or list are kept per game for good (localStorage "gm.lib.<game>"); the rest while Mods is open, so the roster
// doesn't lose them, and with each step in the history, so Back from another page finds the list as it was. The search
// is kept for each page on its own, so one typed in All mods never leaves a character's page empty. Show in Mods takes
// off filters that hide the mod. Owner: LIBRARY area (docs/spec.md, "Library").
import { useCallback, useDeferredValue, useEffect, useMemo, useState } from "react";
import type { GameId, ModEntry } from "../../lib/api";
import { consumeRoute, keepOnPage, keptOnPage, patchRoute, useNav, useRoute } from "../../lib/store";
import { useQueuedMods } from "../browse/cardQueue";
import { updateDue } from "./actions";
import { modMatches, searchWords } from "./data";
import { libKind, type LibKind } from "./kinds";
import { onlyList } from "./only";
import { getUpdates } from "./actions";
import { useShowRequest } from "./reveal";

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

interface Kept { show: Show; flag: Flag | null; picks: Pick[] }
/** By game, apart for All mods and for the characters' and types' screens: On picked in All mods doesn't leave mods out
 *  of a character opened from there. */
const kept = new Map<string, Kept>();
/** What each page was searched for, by game and page ("all" for All mods, else the pick it lists). */
const searches = new Map<string, string>();
const searchKey = (game: GameId, page: Pick | "all") => `${game}|${page}`;
/** All of them as a step in the history had them, so Back from another page (a mod's page in Browse) finds the list as
 *  it was. */
interface Step extends Kept { page: Pick | "all"; search: string }
const STEP = "mods.filters";
/** Mods was left: the next visit starts on every mod. */
export const forgetFilters = () => { kept.clear(); searches.clear(); };
/** The page is about to open from the roster: it starts without the search it had the last time. */
export const forgetSearch = (game: GameId, page: Pick) => { searches.delete(searchKey(game, page)); };

function loadPrefs(game: string): Prefs {
  try {
    const saved = JSON.parse(localStorage.getItem(`gm.lib.${game}`) ?? "{}") as Partial<Prefs>;
    return { sort: saved.sort ?? DEFAULT_PREFS.sort, view: saved.view ?? DEFAULT_PREFS.view };
  }
  catch { return DEFAULT_PREFS; }
}

/** The mods to list and the type of each one without a character. Every installed mod shows: "Mods for adults:
 *  hidden" only keeps them out of Browse, and here their pictures blur or are left out (Preview.tsx, pictureOf). */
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

/** The filters and what they leave of `base` (the mods of the group, or every mod for All mods). `page` is the group
 *  as a pick, or "all" for All mods, whose picks narrow `base` first, and the counts follow them. */
export function useModsView(gid: GameId, base: ModEntry[], kinds: Map<string, LibKind>, page: Pick | "all") {
  const pickable = page === "all";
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
  const [was] = useState(() => { const s = keptOnPage<Step>(STEP); return s?.page === page ? s : undefined; });
  const side = `${gid}|${pickable ? "all" : "one"}`;
  const [show, setShow] = useState<Show>(() => (was ?? kept.get(side))?.show ?? "all");
  const [flag, setFlag] = useState<Flag | null>(() => (was ?? kept.get(side))?.flag ?? null);
  const here = searchKey(gid, page);
  const [search, setSearch] = useState(() => route.search ?? was?.search ?? searches.get(here) ?? "");
  // [ and ] or the list swap the page in place: the next one has its own search
  const [searched, setSearched] = useState(here);
  if (searched !== here) { setSearched(here); setSearch(route.search ?? searches.get(here) ?? ""); }
  const [picks, setPicks] = useState<Pick[]>(() => (was ?? kept.get(side))?.picks ?? []);
  useEffect(() => { kept.set(side, { show, flag, picks }); }, [side, show, flag, picks]);
  useEffect(() => { searches.set(here, search); }, [here, search]);
  // every step made while the list shows (opening a mod's details) keeps them too
  const { n: step } = useNav();
  useEffect(() => { keepOnPage(STEP, { page, search, show, flag, picks } satisfies Step); }, [step, page, search, show, flag, picks]);
  // the box updates at once; the list follows when the typing lets it
  const dSearch = useDeferredValue(search);
  // a route's search fills the box once, and a route's filter turns on ({ view: "library", flag: "favourites" })
  useEffect(() => { if (route.search) { setSearch(route.search); consumeRoute(["search"]); } }, [route.search]);
  useEffect(() => {
    const f = route.flag;
    if (f === "updates" || f === "favourites") { if (f === "favourites" || !pickable) setFlag(f); consumeRoute(["flag"]); }
  }, [route.flag, pickable]);

  // one list of mods and nothing else (the ones just brought in): it opens without the filters that were on
  const only = pickable ? onlyList(route.only) : null;
  const [onlyWas, setOnlyWas] = useState<typeof only>(null);
  if (only !== onlyWas) { setOnlyWas(only); if (only && !was) { setSearch(""); setShow("all"); setFlag(null); setPicks([]); } }
  const own = useMemo(() => {
    const of = only ? base.filter((m) => only.ids.has(m.id)) : base;
    return pickable && picks.length ? of.filter((m) => inPicks(m, picks, kinds)) : of;
  }, [base, only, pickable, picks, kinds]);
  // Updates and Favourites show while any mod of the group has one, not only the picked ones, so ticking characters in
  // All mods doesn't make Favourites come and go and move the row. All mods has the Updates tab beside it instead
  const has = useMemo(() => ({ updates: !pickable && base.some((m) => m.updateAvailable), favourites: base.some((m) => m.favorite) }), [base, pickable]);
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
  const showEvery = () => patchRoute({ only: undefined });
  const filtersOn = !!only || show !== "all" || !!flag || !!search.trim() || (pickable && picks.length > 0);
  const clearFilters = () => { setSearch(""); setShow("all"); setFlag(null); if (pickable) setPicks([]); if (only) showEvery(); };
  // Show in Mods for a mod the filters hide: they come off, and the grid takes the request once its card is there
  useShowRequest(gid, (id) => {
    if (!pickable && filtersOn && base.some((m) => m.id === id) && !shown.some((m) => m.id === id)) clearFilters();
    return false;
  }, shown);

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

  return { gid, only, showEvery, prefs, setPrefs, show, setShow, flag, setFlag, search, setSearch, picks, setPicks, own, has, counts, shown, filtersOn, clearFilters, due, going, updating, updated, updateAll };
}
export type ModsView = ReturnType<typeof useModsView>;
