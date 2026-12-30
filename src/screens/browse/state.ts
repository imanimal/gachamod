// Shared state for the GameBanana browser: the filters, what the library has (installed and archived mods by
// GameBanana id) and opening a mod's page. Owner: BROWSE area.
//
// Which filters stay. Browse, Home's small browser and each character's or type's Online tab have their own set, so
// a search on one never turns up on another.
//   Back and Forward       the page as it was, filters and place: each step of the history keeps its own (BrowseStep)
//   Browse in the sidebar  as it was left, for half an hour, except when it was left with nothing found: that starts plain
//   a link, a search, See all, a character from elsewhere   only what the link names (openWithFilters, the route)
//   after a restart        plain. Saved filter sets are what lasts (saved.ts)
// For you is a page of its own (ForYou.tsx) and none of this is on it.
import { useEffect, useSyncExternalStore } from "react";
import { library, type ArchiveEntry, type GameId, type ModChange, type ModEntry } from "../../lib/api";
import { type GbCategoryRef, type GbKind, type GbSort } from "../../lib/gamebanana";
import { closeRoute, currentGame, currentRoute, go, goAgain, goIn, keepOnPage, keptOnPage, onApp } from "../../lib/store";
import { onPublish } from "../library/data";
import { t } from "../../lib/i18n";
import { isBlocked } from "../../lib/blockedMods";
import { toast } from "../../ui/toast";
import { comingIn } from "./useQueue";

// ── filters ──

/** GameBanana's sorts. "relevance" only goes with a search. */
export type BrowseSort = GbSort;

export interface BrowseFilters {
  sort: BrowseSort;
  /** One type of mod (outfits, tools ...); null is every type. */
  kind: GbKind | null;
  /** A category that isn't a character ("UI", "Weapons"). */
  category: GbCategoryRef | null;
  /** A character's name. */
  character: string | null;
  /** Only mods that pass the Trending filter, which also leaves out mods the user has. */
  hq: boolean;
  /** Leave out mods already in the library. */
  hideInstalled: boolean;
  /** Only creators the user follows. */
  followed: boolean;
  /** Search text (not remembered between sessions). */
  search: string;
}

export const SORTS: Array<{ value: BrowseSort; label: string; title: string }> = [
  { value: "relevance", label: t("Relevance"), title: t("Best match for the search first") },
  { value: "ripe", label: t("New and popular"), title: t("New and just updated mods that people are looking at, like the Ripe tab on GameBanana") },
  { value: "newest", label: t("New"), title: t("Newest first") },
  { value: "updated", label: t("Updated"), title: t("Recently updated mods") },
  { value: "week", label: t("Popular this week"), title: t("Most liked of the mods added in the last 7 days") },
  { value: "month", label: t("Popular this month"), title: t("Most liked of the mods added in the last 30 days") },
  { value: "popular", label: t("Most downloaded"), title: t("Most downloaded of all time") },
  { value: "likes", label: t("Most liked"), title: t("Most liked of all time") },
  { value: "views", label: t("Most viewed"), title: t("Most viewed of all time") },
];
export const sortLabel = (s: BrowseSort) => SORTS.find((x) => x.value === s)?.label ?? t("Most downloaded");
export const sortTitle = (s: BrowseSort) => SORTS.find((x) => x.value === s)?.title;

/** `en`: the English label, to match GameBanana's category names. */
export const KINDS: Array<{ value: GbKind; en: string; label: string; title: string }> = [
  { value: "outfit", en: "Outfits", label: t("Outfits"), title: t("Character outfits and model edits") },
  { value: "texture", en: "Recolors and textures", label: t("Recolors and textures"), title: t("Recolors, makeup, face, and texture edits") },
  { value: "weapon", en: "Weapons", label: t("Weapons"), title: t("Weapon models") },
  { value: "tool", en: "Tools and fixes", label: t("Tools and fixes"), title: t("Shaders, effect removers, camera mods, and other fixes") },
  { value: "ui", en: "UI", label: t("UI"), title: t("Menus, icons, and loading screens") },
  { value: "other", en: "Other", label: t("Other"), title: t("NPCs, objects, skins filed under no character, and the rest") },
];
/** A type's tip for one game (Other names Bangboo in Zenless Zone Zero). */
export const kindTitle = (k: { value: GbKind; title: string }, game: GameId) =>
  k.value === "other" && game === "zzz" ? t("NPCs, Bangboo, objects, skins filed under no character, and the rest") : k.title;
export const kindLabel = (k: GbKind | null) => (k ? KINDS.find((x) => x.value === k)?.label ?? t("All types") : t("All types"));

/** What a visit starts with: GameBanana's Ripe feed (new and just updated mods getting attention), nothing filtered. */
export const DEFAULTS: BrowseFilters = { sort: "ripe", kind: null, category: null, character: null, hq: false, hideInstalled: false, followed: false, search: "" };

/** Which browser a set of filters is for: Browse, Home's small one, a character's Online tab ("char:Ellen Joe") or a
 *  type's ("kind:ui"). */
export type BrowseWhere = "browse" | "home" | `char:${string}` | `kind:${string}`;
const keyOf = (game: GameId, where: BrowseWhere) => `${game}|${where}`;

const filters = new Map<string, BrowseFilters>();
const filterSubs = new Set<() => void>();
/** The sort from before a search switched to Relevance, put back when the search is cleared. */
const sortBeforeSearch = new Map<string, BrowseSort>();

// filters were kept in storage between starts once
try { for (const k of Object.keys(localStorage)) if (k.startsWith("gm.browse.filters.")) localStorage.removeItem(k); } catch { /* storage off */ }

function readFilters(k: string): BrowseFilters {
  const hit = filters.get(k);
  if (hit) return hit;
  const f: BrowseFilters = { ...DEFAULTS };
  filters.set(k, f);
  return f;
}

export function getFilters(game: GameId, where: BrowseWhere = "browse"): BrowseFilters { return readFilters(keyOf(game, where)); }

const sameFilters = (a: BrowseFilters, b: BrowseFilters) => (Object.keys(DEFAULTS) as Array<keyof BrowseFilters>).every((x) => a[x] === b[x]);

/** The filters after a change. A character and a category take each other's place. A new search sorts by relevance, and
 *  clearing it puts the sort back. */
function changed(k: string, cur: BrowseFilters, patch: Partial<BrowseFilters>): BrowseFilters {
  const next = { ...cur, ...patch };
  if (patch.character) next.category = null;
  if (patch.category) next.character = null;
  if (patch.sort === undefined && next.search && !cur.search) next.sort = "relevance";
  if (next.sort === "relevance") {
    if (!next.search) next.sort = sortBeforeSearch.get(k) ?? DEFAULTS.sort;
    else if (cur.sort !== "relevance") sortBeforeSearch.set(k, cur.sort);
  }
  return next;
}

function put(k: string, next: BrowseFilters) {
  if (sameFilters(readFilters(k), next)) return;
  filters.set(k, next);
  filterSubs.forEach((f) => f());
}

/** Change some filters, in place. */
export function setFilters(game: GameId, patch: Partial<BrowseFilters>, where: BrowseWhere = "browse") {
  const k = keyOf(game, where);
  put(k, changed(k, readFilters(k), patch));
}

/** Only these filters, and nothing left over from before. */
function only(k: string, patch: Partial<BrowseFilters>): BrowseFilters {
  sortBeforeSearch.delete(k);
  return changed(k, DEFAULTS, patch);
}

/** Browses about to open with filters someone asked for, by when: they aren't dropped or replaced by the last visit's. */
const asked = new Map<string, number>();

/** Browse with only these filters, set before the page opens (the caller goes there). */
export function openWithFilters(game: GameId, patch: Partial<BrowseFilters>) {
  const k = keyOf(game, "browse");
  put(k, only(k, patch));
  asked.set(k, Date.now());
}

/** Open Browse with only these filters, as a step of its own: from Browse too, so Back brings the last ones back. */
export function openBrowse(game: GameId, patch: Partial<BrowseFilters>) {
  openWithFilters(game, patch);
  goAgain({ view: "browse" });
}

/** Browse for one character or category: a click on its name. From Browse itself the sort and the filters stay, since the mod that
 *  was clicked fits them; only the search goes. False when Browse shows that already. */
export function browseFor(game: GameId, one: { character: string } | { category: GbCategoryRef }): boolean {
  const r = currentRoute(), k = keyOf(game, "browse");
  if (currentGame()?.id !== game) {
    openWithFilters(game, one);
    goIn(game, { view: "browse" });
    return true;
  }
  if (r.view !== "browse" || r.tab || r.user) { openBrowse(game, one); return true; }
  const f = readFilters(k);
  if (!f.search && ("character" in one ? f.character?.toLowerCase() === one.character.toLowerCase() : f.category?.id === one.category.id)) {
    if (!r.modId && !r.toolId) return false;
    closeRoute(["modId", "toolId"]);
    return true;
  }
  openBrowse(game, { ...f, search: "", sort: f.sort === "relevance" ? sortBeforeSearch.get(k) ?? DEFAULTS.sort : f.sort, ...one });
  return true;
}

/** The picks for you, a page of its own next to Browse (ForYou.tsx). */
export const openForYou = () => go({ view: "browse", tab: "foryou" });

/** What a step of the history keeps of the browser on it, for Back and Forward. `scroll` and `limit`: the full grid's
 *  place, how far it was scrolled and how many cards it showed. `hid`: the mods you hid show. */
export interface BrowseStep { k: string; f: BrowseFilters; scroll: number; limit: number; hid?: boolean }
const STEP = "gb-browser";
const stepOf = (k: string): BrowseStep | undefined => { const s = keptOnPage<BrowseStep>(STEP); return s?.k === k ? s : undefined; };

/** Back in the sidebar's Browse within this long finds it as it was left: a quick look at Downloads or a mod. */
const KEEP_MS = 30 * 60 * 1000;
/** How a browser was left, by when. */
const left = new Map<string, { at: number; scroll: number; limit: number; empty: boolean }>();

/** Called once as a browser mounts, before it reads its filters: picks them by how the page was reached (the rules at
 *  the top). Doesn't notify, since nothing shows them yet. Returns the place to scroll back to, if any. */
export function beginVisit(game: GameId, where: BrowseWhere = "browse"): { scroll: number; limit: number } | null {
  const k = keyOf(game, where);
  const step = stepOf(k);
  if (step) { filters.set(k, step.f); return { scroll: step.scroll, limit: step.limit }; }
  const r = where === "browse" ? routeFilters() : null;
  if (r) { filters.set(k, only(k, r)); return null; }
  const at = asked.get(k);
  if (at !== undefined && Date.now() - at < 5000) return null;
  const was = left.get(k);
  if (was && !was.empty && Date.now() - was.at < KEEP_MS) return was;
  filters.set(k, only(k, {}));
  return null;
}

/** The search or character a route to Browse names, null when it names none. */
export function routeFilters(r = currentRoute()): Partial<BrowseFilters> | null {
  if (r.view !== "browse" || (r.search === undefined && !r.character)) return null;
  return { search: r.search?.trim() ?? "", character: r.character ?? null };
}
/** The same for a route that comes while Browse shows. Whether it named any. */
export function takeRouteFilters(game: GameId): boolean {
  const r = routeFilters();
  const k = keyOf(game, "browse");
  if (r) put(k, only(k, r));
  return !!r;
}

/** The browser on this step of the history: what the step kept, put back when it is another step than `now`'s, or a new
 *  record for a step that has none yet. */
export function enterStep(game: GameId, where: BrowseWhere, now: BrowseStep | null, at: { scroll: number; limit: number }): { step: BrowseStep; back: boolean } {
  const k = keyOf(game, where);
  const had = stepOf(k);
  if (had) {
    if (had === now) return { step: had, back: false };
    // a page a mod was closed on starts with what the page before it kept: its own copy from here on
    const step = { ...had };
    keepOnPage(STEP, step);
    if (now) put(k, step.f);
    return { step, back: !!now };
  }
  const step: BrowseStep = { k, f: readFilters(k), ...at };
  keepOnPage(STEP, step);
  return { step, back: false };
}

/** A browser closed: `empty`, with nothing found. */
export function endVisit(game: GameId, where: BrowseWhere, at: { scroll: number; limit: number }, empty: boolean) {
  left.set(keyOf(game, where), { at: Date.now(), scroll: at.scroll, limit: at.limit, empty });
}

/** Browse shows what was asked for, if anything was: used up. */
export const endAsked = (game: GameId): boolean => asked.delete(keyOf(game, "browse"));

const subFilters = (f: () => void) => { filterSubs.add(f); return () => { filterSubs.delete(f); }; };
export function useFilters(game: GameId, where: BrowseWhere = "browse"): BrowseFilters {
  return useSyncExternalStore(subFilters, () => readFilters(keyOf(game, where)));
}

// ── what the library has ──

export interface LibIndex {
  /** Installed mods by GameBanana mod id. */
  byMod: Map<number, ModEntry[]>;
  /** Removed mods (trash or archive) by GameBanana mod id, only for mods not installed now. */
  archived: Map<number, ArchiveEntry>;
  /** How many installed mods a character has, by lowercased name. */
  chars: Map<string, number>;
  /** Every installed mod's name, letters and digits only. */
  names: string[];
  /** Installed mods without a page that have a picture to know it by (findPage.ts). */
  loose: ModEntry[];
  /** Installed mods without a GameBanana mod of their own, by the page in their notes (a library from a tool's page). */
  noted: Map<string, ModEntry>;
}
const EMPTY: LibIndex = { byMod: new Map(), archived: new Map(), chars: new Map(), names: [], loose: [], noted: new Map() };
const bareName = (s: string) => s.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, "");
/** The installed copies of a mod another one needs, by its page. `known`: one is here by its name, without a link to that page (the core
 *  goes by both too, install.rs `say_needed`). */
export function neededHere(lib: LibIndex, need: { id: number; name: string }): { mods: ModEntry[]; known: boolean } {
  const mods = lib.byMod.get(need.id) ?? [], name = bareName(need.name);
  return { mods, known: mods.length > 0 || (name.length > 4 && lib.names.some((n) => n.includes(name))) };
}
const libs = new Map<GameId, LibIndex>();
const libLoading = new Map<GameId, Promise<void>>();
const libSubs = new Set<() => void>();
/** Games whose index changed while nothing showed it: read again on next use, not on every toggle in Mods. */
const libStale = new Set<GameId>();
/** Games whose index changed while it was being read: read once more after. */
const libAgain = new Set<GameId>();
let wired = false;

/** Over once it has read all that was there when it was called. */
function loadLib(game: GameId): Promise<void> {
  const now = libLoading.get(game);
  if (now) { libAgain.add(game); return now; }
  const read = (async () => {
    try { do { libAgain.delete(game); await readLib(game); } while (libAgain.has(game)); } finally { libLoading.delete(game); }
  })();
  libLoading.set(game, read);
  return read;
}

async function readLib(game: GameId) {
  const [list, archive] = await Promise.all([
    library.list(game).catch(() => [] as ModEntry[]),
    // the archive command may not exist yet in every build: no archive then
    library.archive(game).catch(() => [] as ArchiveEntry[]),
  ]);
  // a new one is in once its install is over, on or off as it stays (useQueue.ts)
  const coming = comingIn(game), had = new Set([...libs.get(game)?.byMod.values() ?? []].flat().map((e) => e.id));
  const lib = coming.size ? list.filter((e) => !coming.has(e.source?.modId ?? 0) || had.has(e.id)) : list;
  const byMod = new Map<number, ModEntry[]>(), chars = new Map<string, number>();
  for (const e of lib) if (e.character) chars.set(e.character.toLowerCase(), (chars.get(e.character.toLowerCase()) ?? 0) + 1);
  for (const e of lib) if (e.source?.modId) byMod.set(e.source.modId, [...(byMod.get(e.source.modId) ?? []), e]);
  const archived = new Map<number, ArchiveEntry>();
  for (const a of Array.isArray(archive) ? archive : []) {
    const id = a?.source?.modId;
    if (id && !byMod.has(id) && !archived.has(id)) archived.set(id, a);
  }
  libs.set(game, { byMod, archived, chars, names: lib.map((e) => bareName(e.name)), loose: lib.filter((e) => !e.source && !!e.preview), noted: new Map(lib.flatMap((e) => (!e.source && e.notes ? [[e.notes, e] as const] : []))) });
  libSubs.forEach((f) => f());
}

/** The index with what is in the library now, for a game something asked about. */
export const libIndexRead = (game: GameId): Promise<void> => (libs.has(game) ? loadLib(game) : Promise.resolve());

function wire() {
  if (wired) return;
  wired = true;
  const reload = (game: GameId) => {
    if (!libs.has(game)) return;
    if (libSubs.size) void loadLib(game); else libStale.add(game);
  };
  void library.onChanged((p) => reload(p.game)).catch(() => {});
  onApp((e) => { if (e.type === "library-refresh") reload(e.game); });
  // a mod turned on or off here or in Mods: patch the index in place, no reads
  onPublish((game, change) => { if (!patchLib(game, change)) reload(game); });
}

/** Swaps changed entries into the index when each one is already there under its mod id (a toggle, a rename). A
 *  removal, a new install or a moved link can shift the archive too, so those return false and read it again. */
function patchLib(game: GameId, change: ModChange): boolean {
  const cur = libs.get(game);
  if (!cur || libLoading.has(game) || change.removed.length) return false;
  if (!change.changed.length) return true;
  const byMod = new Map(cur.byMod);
  for (const e of change.changed) {
    const id = e.source?.modId;
    const list = id ? byMod.get(id) : undefined;
    if (!list?.some((x) => x.id === e.id && x.character === e.character)) return false;
    byMod.set(id!, list.map((x) => (x.id === e.id ? e : x)));
  }
  libs.set(game, { ...cur, byMod });
  libSubs.forEach((f) => f());
  return true;
}

/** The library index of a game, loading it on first use and keeping it current. */
const subLib = (f: () => void) => { libSubs.add(f); return () => { libSubs.delete(f); }; };
export function useLibIndex(game: GameId | null | undefined): LibIndex {
  useEffect(() => { if (game) libIndexNow(game); }, [game]);
  return useSyncExternalStore(subLib, () => (game ? libs.get(game) ?? EMPTY : EMPTY));
}

/** The same, read once (for menus). Starts loading when it isn't there yet. */
export function libIndexNow(game: GameId): LibIndex {
  wire();
  if ((!libs.has(game) || libStale.has(game)) && !libLoading.has(game)) { libStale.delete(game); void loadLib(game); }
  return libs.get(game) ?? EMPTY;
}

// ── a mod's page ──

/** Open a GameBanana mod's page over the current page (a step in the history, so Back closes it). */
export function openGbMod(id: number) {
  if (isBlocked(id)) { toast(t("gachamod doesn't have this mod."), true); return; }
  const { toolId: _, ...r } = currentRoute();
  go({ ...r, modId: id });
}
export function closeGbMod() { closeRoute(["modId"]); }

/** Open a GameBanana tool's page (a fixer) over the current page, the same way. It takes the place of an open mod
 *  page or mod details (Back brings them back). */
export function openGbTool(id: number) {
  const { modId: _, ...r } = currentRoute();
  go({ ...r, toolId: id });
}
export function closeGbTool() { closeRoute(["toolId"]); }

/** The GameBanana mod id the route opens, if any: a number anywhere, a numeric text in Browse. */
export function gbModOfRoute(r: { view: string; modId?: string | number }): number | null {
  if (typeof r.modId === "number") return r.modId > 0 ? r.modId : null;
  if (r.view === "browse" && typeof r.modId === "string" && /^\d+$/.test(r.modId)) return Number(r.modId);
  return null;
}
