// The GameBanana browser as a component: the Browse screen, Home's embedded browser and a character page's Online tab
// all use it, each with filters of its own (./state.ts says which stay between visits). Expand on Home opens the full
// browser with Home's filters. Everything that narrows the list is in one table (`narrowed`): the chips, Clear filters and
// what an empty list says come from it, so none of them can leave a filter out. Owner: BROWSE area.
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { errorText, type GameId, type GameState } from "../../lib/api";
import { aiShown, askAi, useAiShow } from "../../lib/ai";
import { FRONT_PER, categories, creatorPages, filterHq, inOrder, isAbort, isUnfiled, keepFront, keptFront, kindCategory, listByCreators, listMods, listOther, modsByNamedCreator, otherPlaces, useCharacterListOrNull, wordsFirst, type GbCard, type GbCategoryRef, type GbKind, type OtherPlaces } from "../../lib/gamebanana";
import { oxford } from "../../lib/notes";
import { ideasTask, surpriseMe } from "../../lib/recommend";
import { ratingChoicesPref, useCreators, useHiddenMods, useNsfw, type NsfwMode } from "../../lib/prefs";
import { adultSetApart, useAdult } from "../../lib/adult";
import { pressed } from "../../lib/clickWait";
import { consumeRoute, go, useGames, useNav, useRoute } from "../../lib/store";
import { Button, Chip, Empty, IconButton, Menu, SearchField, Toggle, Waiting } from "../../ui/kit";
import { openMenu } from "../../ui/ContextMenu";
import { Icon } from "../../ui/Icon";
import { NameField, useRenameClick } from "../../ui/Rename";
import { Popover } from "../../ui/Popover";
import { toast } from "../../ui/toast";
import { Banner } from "./Banner";
import { BannerSwitch } from "./BrowseSettings";
import { CharRow } from "./CharRow";
import { inPlace, isFront } from "./frontPage";
import { HiddenMods } from "./HiddenMods";
import { IsThis } from "./IsThis";
import { usePull } from "./Pull";
import { CardSkeleton, ModCard } from "./ModCard";
import { moveInGrid } from "../library/gridNav";
import { FAR_AHEAD } from "../library/useBatched";
import { inWindow, useRest } from "../../ui/firstFrame";
import { WaitTip } from "../../ui/WaitTip";
import { AdultSwitch } from "./AdultSwitch";
import { applySaved, describe, isPlain, matching, removeSaved, renameSaved, saveFilters, useSavedFilters } from "./saved";
import { isPaste, linkInSearch, type SearchLink } from "./links";
import { KINDS, SORTS, DEFAULTS, beginVisit, endAsked, endVisit, enterStep, kindLabel, kindTitle, openForYou, openWithFilters, setFilters, sortLabel, sortTitle, takeRouteFilters, useFilters, useLibIndex, type BrowseFilters, type BrowseSort, type BrowseStep, type BrowseWhere } from "./state";
import type { GbCategoryRef as Cat } from "../../lib/gamebanana";
import "./browse.css";
import "./gb-inline.css";
import { LazyImg } from "../../ui/LazyImg";
import { useHint } from "../../shell/hints";
import { gameShort } from "../../lib/games";
import { t, tn } from "../../lib/i18n";

export interface GbBrowserProps {
  game: GameId;
  /** Smaller, for Home: fewer filters showing, a fixed height. `onExpand` opens the full browser (default: Browse). */
  embedded?: boolean;
  /** In the menu over a game: the character on screen there (`seenNow`), or the last one (CharRow.tsx). */
  seen?: string | null; seenNow?: boolean;
  onExpand?: () => void;
  /** Fixed to one character (a character page): the character filter is hidden. */
  character?: string;
  /** Fixed to one type of mod (a type page in Mods): the type, character, and category filters are hidden. */
  kind?: GbKind;
  /** Draws the page's header with the search, sort and filters in it, so they stay in reach where a scrolled header stays. */
  header?: (controls: ReactNode) => ReactNode;
}

export function GbBrowser(props: GbBrowserProps) {
  const games = useGames();
  const game = games.find((g) => g.id === props.game);
  if (!game) return null;
  const where: BrowseWhere = props.embedded ? "home" : props.character ? `char:${props.character}` : props.kind ? `kind:${props.kind}` : "browse";
  return <Browser key={`${game.id}|${where}`} {...props} gs={game} where={where} />;
}

interface Query {
  game: GameId;
  gbId: number;
  sort: BrowseSort;
  /** One type of mod, or null for all. */
  kind: GbKind | null;
  categoryId: number | null;
  /** Other with no category picked: every Other category at once (gamebanana.ts, listOther). */
  other: OtherPlaces | null;
  search: string;
  hq: boolean;
  /** Followed creators' ids when "only followed" is on. */
  followed: number[] | null;
  prio: number[];
  per: number;
  /** The page is this list, so it goes before what the rest of the app asks for. */
  urgent: boolean;
}

interface Pages { items: GbCard[]; pinned: GbCard[]; page: number; complete: boolean; loading: boolean; error: string | null; dropped: number }
const START: Pages = { items: [], pinned: [], page: 0, complete: false, loading: true, error: null, dropped: 0 };
/** What each listing had loaded, by its query, for as long as GameBanana's answers themselves are kept
 *  (lib/gamebanana.ts), so coming back to Browse draws its cards in the first frame. */
const kept = new Map<string, { at: number; pages: Pages }>();
const KEEP_MS = 5 * 60_000;
const keptPages = (key: string): Pages | null => { const k = kept.get(key); return k && Date.now() - k.at < KEEP_MS ? k.pages : null; };
function keepPages(key: string, pages: Pages) {
  const at = kept.get(key)?.at;
  kept.delete(key);
  // the oldest answer in it decides how long it stays
  kept.set(key, { at: at !== undefined && Date.now() - at < KEEP_MS ? at : Date.now(), pages });
  if (kept.size > 12) kept.delete(kept.keys().next().value!);
}

/** The first page as the last start or visit had it: it shows while GameBanana is asked again. */
function frontOf(q: Query | null): Pages | null {
  const f = q && isFront(q) ? keptFront(q.gbId) : null;
  return f && { ...START, items: f.items, pinned: f.pinned.filter((c) => c.submitter && q!.prio.includes(c.submitter.id)) };
}
/** How long the list waits for what stands over it (prioritized creators, a creator the search names). */
const HEAD_MS = 1500;
const orLate = <T,>(p: Promise<T>) => Promise.race([p, new Promise<null>((r) => window.setTimeout(() => r(null), HEAD_MS))]);

/** Pages of mods for a query. `inUse`: somebody scrolled or points at a card, so the ones on screen stay where they are. Each fetch reads pages until `want` mods pass the filters (at most 4 pages a time, 6
 *  with Trending), so the browser can keep a batch ready below the ones it shows. */
function usePages(q: Query | null, key: string, shown: (c: GbCard) => boolean, want: number, inUse: () => boolean) {
  const [st, setSt] = useState<Pages>(() => (q && keptPages(key)) || frontOf(q) || START);
  const ref = useRef(st);
  ref.current = st;
  const shownRef = useRef(shown);
  shownRef.current = shown;
  const wantRef = useRef(want);
  wantRef.current = want;
  const inUseRef = useRef(inUse);
  inUseRef.current = inUse;
  const ctrl = useRef<AbortController | null>(null);

  const fetchPages = useCallback(async (reset: boolean) => {
    if (!q) return;
    ctrl.current?.abort();
    const c = new AbortController();
    ctrl.current = c;
    const signal = c.signal;
    let { items, pinned, page, complete, dropped } = reset ? START : ref.current;
    // the ref is set right away so a `more` in the same tick sees this fetch running
    const set = (s: Pages) => { ref.current = s; setSt(s); };
    const old = reset ? frontOf(q) : null;
    set(reset ? old ?? START : { ...ref.current, loading: true, error: null });
    // decided once, when the new page is here: the kept cards stay in their places with the new ones after them
    let stay: boolean | null = null;
    const seen = new Set([...items, ...pinned].map((i) => i.id));
    const prio = new Set(q.prio);
    const put = (loading: boolean, error: string | null = null) => {
      if (signal.aborted) return;
      if (old && !page) { set({ ...old, loading, error }); return; }
      stay ??= !!old && inUseRef.current();
      const now = { items, pinned, page, complete, loading, error, dropped };
      set(old && stay ? { ...now, items: inPlace(old.items, [...pinned, ...items]), pinned: old.pinned } : now);
      if (loading || error) return;
      keepPages(key, now);
      if (reset && isFront(q)) keepFront(q.gbId, { items, pinned });
    };
    // with nothing kept, the first page shows as it comes in
    let headed = !q.prio.length;
    const part = (list: GbCard[]) => { if (!signal.aborted && !old && !page && headed) set({ ...START, pinned, items: list.filter((i) => !seen.has(i.id)) }); };
    try {
      const sort = q.sort;
      const listing = (n: number) => { const lq = { gbGameId: q.gbId, page: n, perPage: q.per, sort, categoryId: q.categoryId, search: q.search, signal, urgent: q.urgent, onPart: n === 1 && !q.hq && !q.other ? part : undefined }; return q.other ? listOther(q.other, lq) : listMods(lq); };
      const take = async (list: GbCard[]) => {
        let fresh = list.filter((i) => !seen.has(i.id));
        fresh.forEach((i) => seen.add(i.id));
        if (q.hq) { const before = fresh.length; fresh = await filterHq(fresh, q.gbId, prio, signal, q.kind); dropped += before - fresh.length; }
        return fresh;
      };
      // a search's best matches show once all the pages it starts with are here, so the mods with every word stand first from the start
      const first = reset && sort === "relevance" && q.search.trim() && !q.followed ? Array.from({ length: Math.min(4, Math.max(2, Math.ceil(wantRef.current / 15))) }, (_, i) => listing(i + 1)) : [];
      first.forEach((p) => p.catch(() => {}));
      if (q.followed) {
        if (!q.followed.length) { complete = true; put(false); return; }
        // the newest of the first creators show while the others are asked for, and what came stays when some don't come
        let failed: unknown = null;
        dropped = 0;
        for await (const p of creatorPages(q.followed, { gbGameId: q.gbId, sort, categoryId: q.categoryId, search: q.search, signal })) {
          items = inOrder([...items, ...await take(p.items)], sort);
          failed ??= p.failed;
          put(true);
        }
        page = 1; complete = !failed;
        put(false, failed ? errorText(failed) : null);
        return;
      }
      // creators the user prioritized come first: their best matches for this view, once, at the top. Sixty of them take many
      // seconds, so the list is asked for at the same time and doesn't wait for the slow ones
      let latePins: Promise<GbCard[]> | null = null;
      const head = reset && q.prio.length && !first.length ? listing(1) : null;
      head?.catch(() => {});
      const pin = (list: GbCard[]) => { pinned = list; pinned.forEach((i) => seen.add(i.id)); };
      if (reset && q.prio.length) {
        const theirs = listByCreators(q.prio.slice(0, 60), { gbGameId: q.gbId, sort, categoryId: q.categoryId, search: q.search, signal, urgent: q.urgent })
          .then((r) => r.items.filter((i) => shownRef.current(i)).slice(0, 6)).catch((e) => { if (isAbort(e)) throw e; return [] as GbCard[]; });
        theirs.catch(() => {});
        const list = await orLate(theirs);
        if (list) pin(list); else latePins = theirs;
        headed = true;
      }
      // GameBanana's mod search doesn't look at who made a mod: a search naming a creator lists their mods first
      let late: Promise<GbCard[]> | null = null;
      if (reset && q.search.trim()) {
        const known = first.length ? Promise.allSettled(first).then((l) => l.flatMap((r) => (r.status === "fulfilled" ? r.value.items : []))) : undefined;
        const named = modsByNamedCreator({ gbGameId: q.gbId, sort, categoryId: q.categoryId, search: q.search, signal }, known).catch((e) => { if (isAbort(e)) throw e; return [] as GbCard[]; });
        named.catch(() => {});
        // reading page after page for a creator takes ten seconds: the matches don't wait for that
        const found = first.length ? await orLate(named) : await named;
        if (!found) late = named;
        else if (found.length) { items = await take(found); if (!first.length) put(true); }
      }
      let tries = 0;
      while (!complete && tries < (q.hq ? 6 : 4) && (page < first.length || items.filter((i) => shownRef.current(i)).length < wantRef.current)) {
        const r = await (first[page] ?? (page ? null : head) ?? listing(page + 1));
        if (signal.aborted) return;
        page++; tries++;
        complete = r.complete;
        items = [...items, ...await take(r.items)];
        if (page <= first.length) items = wordsFirst(items, q.search);
        if (complete || page >= first.length) put(true);
      }
      const pins = await latePins;
      if (pins) pin(pins);
      const found = await late;
      if (found?.length) items = wordsFirst([...await take(found), ...items], q.search);
      put(false);
    } catch (e) {
      if (signal.aborted || isAbort(e)) return;
      put(false, errorText(e));
    }
  }, [q]); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => {
    // a query still waiting on the type or character lists drops the last one's cards, so they don't stay up as if
    // they were the new list
    if (!q) { ctrl.current?.abort(); ref.current = START; setSt(START); return; }
    const had = keptPages(key);
    if (had) { ref.current = had; setSt(had); } else void fetchPages(true);
    return () => ctrl.current?.abort();
  }, [fetchPages, q]); // eslint-disable-line react-hooks/exhaustive-deps

  // Browse stood open while the window was away (the tray, a game): the first page is read again, unless it's in use
  useEffect(() => {
    if (!q || !isFront(q)) return;
    const back = () => { if (!ref.current.loading && !keptPages(key) && !inUseRef.current()) void fetchPages(true); };
    window.addEventListener("focus", back);
    return () => window.removeEventListener("focus", back);
  }, [fetchPages, q]); // eslint-disable-line react-hooks/exhaustive-deps

  const more = useCallback(() => {
    const s = ref.current;
    if (s.loading || s.complete || s.error || s.page === 0) return;
    if (s.items.filter((i) => shownRef.current(i)).length >= wantRef.current) return;
    void fetchPages(false);
  }, [fetchPages]);
  const retry = useCallback(() => { void fetchPages(ref.current.page === 0); }, [fetchPages]);
  return { ...st, more, retry };
}

function Browser({ gs, where, embedded, onExpand, character: fixedChar, kind: fixedKind, seen, seenNow, header }: GbBrowserProps & { gs: GameState; where: BrowseWhere }) {
  const game = gs.id;
  // the Fun pull button takes Surprise me's place while it's on
  const pull = usePull(gs);
  const full = where === "browse";
  // how this page was reached picks the filters and the place to scroll to, before the first frame reads them
  const visited = useRef(false);
  const resume = useRef<{ scroll: number; limit: number } | null>(null);
  if (!visited.current) {
    visited.current = true;
    const place = beginVisit(game, where);
    resume.current = full ? place : null;
  }
  const f = useFilters(game, where);
  const nsfw = useNsfw();
  const view = useAdult();
  const creators = useCreators();
  const installHint = useHint("install");
  const hidden = useHiddenMods();
  const lib = useLibIndex(game);
  // null while the character list loads (a few seconds at most); then a name it lacks is searched for instead
  const charList = useCharacterListOrNull(game);
  const chars = charList ?? NO_CHARS;
  const [cats, setCats] = useState<GbCategoryRef[] | null>(null);
  const aiShow = useAiShow();
  // bumped to empty the search field when a filter change clears the search
  const [clearText, setClearText] = useState(0);
  // `hidden`: Filters opened on the list of mods you hid
  const [menu, setMenu] = useState<{ el: HTMLElement; kind: "sort" | "filters"; hidden?: boolean } | null>(null);
  const bar = useRef<HTMLDivElement>(null);
  // the route's one-shot `filters` (an Undo toast's link): the full browser opens Filters, on the hidden mods if asked
  const wantFilters = useRoute().filters;
  useEffect(() => {
    if (!full || !wantFilters) return;
    const el = bar.current?.querySelector<HTMLElement>(".gbb-filters");
    if (el) setMenu({ el, kind: "filters", hidden: wantFilters === "hidden" });
    consumeRoute(["filters"]);
  }, [full, wantFilters]);
  const savedSets = useSavedFilters(game);
  const savedNow = matching(savedSets, f);
  // one row again whenever Browse opens (owner, 2026-12-27)
  const [charsOpen, setCharsOpen] = useState(false);
  // mods hidden with Not interested show again while this is on (their menu has Show in Browse again)
  const [showHidden, setShowHidden] = useState(false);
  const set = useCallback((p: Partial<BrowseFilters>) => { resume.current = null; setFilters(game, p, where); }, [game, where]);
  const pickChar = useCallback((c: string | null) => set({ character: c }), [set]);

  useEffect(() => {
    let live = true;
    categories(gs.gamebananaId).then((l) => { if (live) setCats(l); }).catch(() => { if (live) setCats([]); });
    return () => { live = false; };
  }, [gs.gamebananaId]);

  const kind = fixedKind ?? f.kind;
  // Other's categories, read once a game when Other is picked
  const [other, setOther] = useState<OtherPlaces | null>(null);
  useEffect(() => {
    if (kind !== "other" || other) return;
    let live = true;
    otherPlaces(gs.gamebananaId).then((p) => { if (live) setOther(p); }).catch(() => { if (live) setOther({ whole: [], loose: [], unfiledIn: [] }); });
    return () => { live = false; };
  }, [kind, other, gs.gamebananaId]);
  const character = fixedKind ? null : fixedChar ?? f.character;
  const charRef = character ? chars.find((c) => c.name.toLowerCase() === character.toLowerCase()) ?? null : null;
  // a character the list doesn't know: search for the name instead
  const waitChars = !!character && charList === null;
  // a type narrows GameBanana's list to its top category where there is one (tools: Other/Misc), then each card's type
  const typeCat = kindCategory(kind, cats ?? []);
  const waitCats = (!!kind && kind !== "other" && cats === null) || (kind === "other" && other === null);
  const categoryId = charRef?.id ?? (character ? null : fixedKind ? typeCat : f.category?.id ?? typeCat);
  // with no category picked, Other reads all of its categories at once (or the whole game when they couldn't be had)
  const bundle = kind === "other" && !categoryId && other && other.whole.length + other.loose.length ? other : null;
  const search = character && !charRef && !waitChars ? [character, f.search].filter(Boolean).join(" ") : f.search;

  const prioIds = useMemo(() => Object.values(creators).filter((c) => c.prio && !c.blocked).map((c) => c.id).sort((a, b) => a - b), [creators]);
  const subIds = useMemo(() => Object.values(creators).filter((c) => (c.sub || c.prio) && !c.blocked).map((c) => c.id).sort((a, b) => a - b), [creators]);
  const key = JSON.stringify([gs.gamebananaId, f.sort, kind, character, categoryId, !!bundle, search, f.hq, f.followed ? subIds : null, prioIds, embedded]);
  const query = useMemo<Query | null>(() => (waitChars || waitCats ? null : {
    game, gbId: gs.gamebananaId, sort: f.sort, kind, categoryId, other: bundle, search, hq: f.hq, followed: f.followed ? subIds : null, prio: prioIds,
    per: FRONT_PER, urgent: !embedded,
  }), [key, waitChars, waitCats]); // eslint-disable-line react-hooks/exhaustive-deps

  // cards show a batch at a time, and the next batch is always loaded before it is needed
  const step = embedded ? 18 : 36;
  const [limit, setLimit] = useState(() => Math.max(step, resume.current?.limit ?? 0));
  useEffect(() => {
    // a return keeps the batch count it had, so the old place is there to scroll back to
    if (query && !resume.current) setLimit(step);
  }, [query, step]);

  /** Why a card is left out, or null when it shows. */
  const leftOut = useCallback((c: GbCard): LeftOut | null => {
    if (c.submitter && creators[String(c.submitter.id)]?.blocked) return "blocked";
    if (!showHidden && hidden.includes(c.id)) return "hid";
    if (view(c) === "hide") return "adults";
    if ((f.hideInstalled || f.hq) && lib.byMod.has(c.id)) return "have";
    // a skin filed under no character counts as Other
    if (kind && (c.kind ?? "outfit") !== kind && !(kind === "other" && (c.unfiled || (other && isUnfiled(c, other))))) return "types";
    return null;
  }, [creators, hidden, showHidden, view, f.hideInstalled, f.hq, kind, other, lib]);
  const shown = useCallback((c: GbCard) => leftOut(c) === null, [leftOut]);

  // Home's copy shows two rows and no more: it measures how many cards fit across, and Expand opens the rest in Browse
  const [cols, setCols] = useState(4);
  const gridObs = useRef<ResizeObserver | null>(null);
  const gridRef = useCallback((el: HTMLDivElement | null) => {
    gridObs.current?.disconnect();
    gridObs.current = null;
    if (!el || !embedded) return;
    const measure = () => {
      const n = getComputedStyle(el).gridTemplateColumns.split(" ").filter(Boolean).length;
      if (n) setCols(n);
    };
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    gridObs.current = ro;
  }, [embedded]);
  const cap = embedded ? cols * 2 : limit;

  const list = useRef<HTMLDivElement>(null);
  const inUse = () => (!embedded && (scroller()?.scrollTop ?? 0) > 8) || !!list.current?.querySelector(".gb-card:hover, .gb-card:focus-within");
  const pages = usePages(query, key, shown, embedded ? cap : limit + step, inUse);
  const pinned = pages.pinned.filter(shown).slice(0, cap);
  const pinnedIds = new Set(pinned.map((p) => p.id));
  const ready = pages.items.filter((i) => shown(i) && !pinnedIds.has(i.id));
  // the first frame has a window's worth of cards
  const rested = useRest();
  const placed = useRef(false);
  if (resume.current?.scroll) placed.current = true;
  const rest = rested || placed.current;
  const items = ready.slice(0, embedded ? Math.max(0, cap - pinned.length) : rest ? limit : Math.min(limit, inWindow(230, 260, 12)));
  const filteredOut = pages.items.length + pages.pinned.length - ready.length - pages.pinned.filter(shown).length;
  const loading = pages.loading || waitChars || waitCats;
  // waiting on GameBanana for cards that should already show (the batch below ran out)
  const waiting = loading && (embedded ? pinned.length + ready.length < cap : ready.length < limit);
  const hasMore = (embedded ? pinned.length + ready.length > cap : ready.length > limit) || !pages.complete;

  // the next batch loads in the background once one is shown
  const { more } = pages;
  useEffect(() => { more(); }, [limit, cap, more]);

  // near the end of the grid, the ready batch shows at once; with none ready, the next one loads
  // Home's copy has no end to scroll to: while the filters leave out everything that came, it reads on by itself
  const stuck = !!embedded && !pages.loading && !pages.complete && !pages.error && !pinned.length && !ready.length;
  useEffect(() => { if (stuck) more(); }, [stuck, pages.page, more]);
  const showMore = useCallback(() => {
    if (ready.length > limit) setLimit((l) => l + step);
    else more();
  }, [ready.length, limit, step, more]);
  const sentinel = useRef<HTMLDivElement>(null);
  const scroller = () => sentinel.current?.closest<HTMLElement>(".view, .ov-scroll") ?? null;
  const [nearEnd, setNearEnd] = useState(0);
  useEffect(() => {
    const el = sentinel.current;
    if (!el || embedded || !rest) return;
    // observing again after every change reports whether the end is still near. Three screens ahead, so the cards are
    // there for their pictures to load that far ahead (ui/LazyImg.tsx).
    const io = new IntersectionObserver((es) => { if (es.some((e) => e.isIntersecting)) setNearEnd((n) => n + 1); }, FAR_AHEAD);
    io.observe(el);
    return () => io.disconnect();
  }, [embedded, rest, items.length, ready.length, pages.loading]);
  useEffect(() => { if (nearEnd) showMore(); }, [nearEnd]); // eslint-disable-line react-hooks/exhaustive-deps

  // This step of the history keeps the filters, how far the page was scrolled and how many cards it showed. Going to
  // another step while Browse shows: Back and Forward put that step's back, and a link's filters start at the top
  const scrollAt = useRef(0);
  const limitRef = useRef(limit);
  limitRef.current = limit;
  const route = useRoute();
  const navN = useNav().n;
  const here = useRef<BrowseStep | null>(null);
  const [backs, setBacks] = useState(0);
  useLayoutEffect(() => {
    if (full) {
      // the first ones were read by beginVisit
      const linked = here.current ? takeRouteFilters(game) : false;
      if (endAsked(game) || linked) {
        if (here.current) scroller()?.scrollTo({ top: 0, behavior: "instant" });
        scrollAt.current = 0;
      }
      if (route.view === "browse") consumeRoute(["search", "character"]);
    }
    const now = enterStep(game, where, here.current, { scroll: scrollAt.current, limit: limitRef.current });
    here.current = now.step;
    if (!now.back) return;
    if (full) { resume.current = { scroll: now.step.scroll, limit: now.step.limit }; setLimit(now.step.limit); }
    setShowHidden(!!now.step.hid);
    setMenu(null);
    // with the same filters nothing new is asked for: drawn again so the place still comes back
    setBacks((n) => n + 1);
  }, [navN, route.search, route.character]); // eslint-disable-line react-hooks/exhaustive-deps
  useLayoutEffect(() => { if (here.current) { here.current.f = f; here.current.limit = limit; here.current.hid = showHidden; } }, [f, limit, showHidden]);
  const emptyRef = useRef(false);
  useLayoutEffect(() => {
    const el = scroller();
    const leave = () => endVisit(game, where, { scroll: scrollAt.current, limit: limitRef.current }, emptyRef.current);
    if (!full || !el) return leave;
    const onScroll = () => { scrollAt.current = el.scrollTop; if (here.current && !resume.current) here.current.scroll = el.scrollTop; };
    el.addEventListener("scroll", onScroll, { passive: true });
    return () => { el.removeEventListener("scroll", onScroll); leave(); };
  }, [full, game, where]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => {
    const want = resume.current;
    if (!want) return;
    const timer = window.setTimeout(() => { resume.current = null; }, 15000);
    if (waiting || (items.length < want.limit && !pages.complete && !pages.error)) return () => window.clearTimeout(timer);
    resume.current = null;
    window.clearTimeout(timer);
    // in the next frame, before it is painted: scrolling lays the page out, so it waits until everything has mounted.
    // Then once more: the page header folds as the page scrolls, which moves it by the height that takes
    const put = (again: boolean) => requestAnimationFrame(() => {
      const el = scroller();
      if (!el) return;
      el.scrollTo({ top: want.scroll, behavior: "instant" });
      scrollAt.current = el.scrollTop;
      if (again) requestAnimationFrame(() => put(false));
    });
    if (want.scroll > 0) put(true);
  }, [waiting, items.length, pages.complete, pages.error, backs]);

  // another search, sort or filter from the scrolled header: its list from the start, right under that header
  const listed = useRef(key);
  useLayoutEffect(() => {
    const el = scroller(), head = el?.querySelector(".page-h.is-stuck");
    const same = listed.current === key;
    listed.current = key;
    if (same || !full || resume.current || !el || !head || !list.current) return;
    const past = head.getBoundingClientRect().bottom + 12 - list.current.getBoundingClientRect().top;
    if (past > 0) el.scrollBy({ top: -past, behavior: "instant" });
  }, [key]); // eslint-disable-line react-hooks/exhaustive-deps

  const toggleFollowed = () => {
    if (!f.followed && !subIds.length) { toast(t("You don't follow anyone yet. Right-click a creator's name and pick Follow")); return; }
    set({ followed: !f.followed });
  };
  const expand = () => { openWithFilters(game, f); (onExpand ?? (() => go({ view: "browse" })))(); };

  // everything on that narrows the list, each with the way to take it off. `bar`: it shows in the bar, so it gets no chip
  const narrowed: Narrow[] = [];
  if (f.search) narrowed.push({ key: "q", label: `"${f.search}"`, icon: "search", bar: true, clear: () => { setClearText((n) => n + 1); set({ search: "" }); } });
  if (!fixedChar && !fixedKind && f.character) narrowed.push({ key: `c:${f.character}`, label: f.character, img: charRef?.icon, icon: "characters", clear: () => set({ character: null }) });
  if (!fixedChar && !fixedKind && f.category && !f.character) narrowed.push({ key: "k", label: f.category.name, icon: "filter", clear: () => set({ category: null }) });
  if (!fixedKind && f.kind) narrowed.push({ key: "t", label: kindLabel(f.kind), icon: "shirt", clear: () => set({ kind: null }) });
  if (f.hq) narrowed.push({ key: "hq", label: t("Trending"), icon: "flame", bar: true, clear: () => set({ hq: false }) });
  if (f.followed) narrowed.push({ key: "f", label: t("Creators you follow"), icon: "feed", clear: () => set({ followed: false }) });
  if (f.hideInstalled) narrowed.push({ key: "i", label: t("Not installed"), icon: "check", clear: () => set({ hideInstalled: false }) });
  // these two sorts only list what was added in the last days
  if (f.sort === "week" || f.sort === "month") narrowed.push({ key: "s", label: sortLabel(f.sort), icon: "sort", bar: true, clear: () => set({ sort: DEFAULTS.sort }) });
  const chips: Array<Omit<Narrow, "bar">> = narrowed.filter((c) => !c.bar);
  if (showHidden) chips.push({ key: "h", label: t("Mods you hid"), icon: "eye", clear: () => setShowHidden(false) });
  // filters inside the Filters button (Trending and the search show in the bar)
  // any set that isn't the plain view can be saved, Trending or a sort on its own too
  const mine = !fixedChar && !fixedKind && f.character ? lib.chars.get(f.character.toLowerCase()) ?? 0 : 0;
  const canSave = !embedded && !savedNow && !isPlain(f);
  // a search for a character's exact name offers the character filter, which finds their mods far better
  const charHit = !fixedChar && !fixedKind && f.search && f.character?.toLowerCase() !== f.search.toLowerCase()
    ? chars.find((c) => c.name.toLowerCase() === f.search.toLowerCase()) ?? null : null;
  const hidden_n = [!fixedKind && f.kind, !fixedKind && !fixedChar && f.category && !f.character, f.followed, f.hideInstalled, showHidden].filter(Boolean).length;
  const clearAll = () => { setClearText((n) => n + 1); setShowHidden(false); set({ ...DEFAULTS, sort: f.sort === "week" || f.sort === "month" || f.sort === "relevance" ? DEFAULTS.sort : f.sort }); };

  const hqTip = kind && kind !== "outfit"
    ? t("The best-liked {kind} for how new they are, about the top fifth, leaving out mods you have. Creators you prioritize always show", { kind: kindLabel(kind).toLowerCase() })
    : t("The best-liked mods for how new they are, about the top fifth of each type, leaving out mods you have. Creators you prioritize always show");
  const surprise = () => { void surpriseMe(game); };
  const surpriseMenu = (e: React.MouseEvent) => {
    e.preventDefault();
    openMenu({ x: e.clientX, y: e.clientY }, [
      pull.on && { label: pull.word, icon: "gem", onClick: pull.run },
      { label: t("Surprise me"), icon: "dice", onClick: surprise },
      { label: t("Show all picks for you"), icon: "sparkle", onClick: openForYou },
      aiShown("extra", aiShow) && { label: t("Ask your chatbot for ideas"), icon: "ai", onClick: () => { void ideasTask(game).then(askAi); } },
    ]);
  };
  /** What's left out and why ("8 you have, 3 for adults, and 1 from creators you blocked"), and how many for adults.
   *  Someone who picked Hide isn't told about mods for adults in the reasons; an empty list says so on its own. */
  const outWhy = () => {
    const n = new Map<LeftOut, number>();
    const seen = new Set<number>();
    for (const c of [...pages.pinned, ...pages.items]) {
      if (seen.has(c.id)) continue;
      seen.add(c.id);
      const w = leftOut(c);
      if (w) n.set(w, (n.get(w) ?? 0) + 1);
    }
    const adults = n.get("adults") ?? 0, by = new Set(n.keys());
    if (nsfw === "hide") n.delete("adults");
    return { n: [...n.values()].reduce((a, b) => a + b, 0), why: oxford([...n].map(([w, k]) => leftOutText(w, k))), adults, by };
  };
  const out = filteredOut > 0 ? outWhy() : null;
  const adultsHidden = nsfw === "hide" && !!out?.adults ? t("Mods for adults are hidden.") : "";
  // an empty list names what emptied it, each with a button that takes it off: the filters that left out what came, or,
  // when GameBanana had nothing to send, everything that was asked for
  const isEmpty = !loading && !pages.error && pages.complete && !items.length && !pinned.length;
  emptyRef.current = isEmpty;
  const noFollows = f.followed && !subIds.length;
  const came = pages.items.length + pages.pinned.length + pages.dropped > 0;
  const blame = !isEmpty ? [] : noFollows ? narrowed.filter((c) => c.key === "f") : narrowed.filter((c) => !came ? c.key !== "hq" && c.key !== "i"
    : c.key === "hq" ? pages.dropped > 0 || !!out?.by.has("have")
    : c.key === "i" ? !!out?.by.has("have")
    : c.key === "t" ? !!out?.by.has("types") || pages.dropped > 0 : false);
  const emptyText = noFollows ? t("Right-click a creator's name and pick Follow, and their mods show here.")
    : !came ? (blame.length > 1 ? t("Nothing on GameBanana matches all of these: {filters}. Take one off to see more.", { filters: oxford(blame.map((c) => c.label)) })
      // the title has the search already
      : blame.length && blame[0]!.key !== "q" ? t("Nothing on GameBanana matches {filter}.", { filter: blame[0]!.label }) : undefined)
    : [pages.dropped > 0 ? tn(pages.dropped, "{n} mod was left out by Trending.", "{n} mods were left out by Trending.") : "",
      out?.n ? tn(out.n, "{n} mod is hidden: {why}.", "{n} mods are hidden: {why}.", { why: out.why }) : "", adultsHidden].filter(Boolean).join(" ") || undefined;

  // the search box's ArrowDown, and Enter once the results are for what's typed, go to the first result
  const firstCard = () => document.querySelector<HTMLElement>(".gbb .gb-grid .gb-card")?.focus();

  const controls = (
    <div ref={bar} className="gbb-bar">
      <BrowseSearch search={f.search} set={set} clear={clearText} placeholder={t("Search {game} mods or creators", { game: gameShort(gs) })} firstCard={firstCard} />
      <Button className="gbb-sort" variant="secondary" icon="sort" iconRight="down" title={sortTitle(f.sort)} onClick={(e) => setMenu(menu?.kind === "sort" ? null : { el: e.currentTarget, kind: "sort" })}>{sortLabel(f.sort)}</Button>
      <Chip on={f.hq} icon="flame" onClick={() => set({ hq: !f.hq })} title={hqTip}>{t("Trending")}</Chip>
      <Button className={`gbb-filters${hidden_n ? " is-on" : ""}`} variant="secondary" icon="filter" iconRight="down"
        title={t("Type, category, creators you follow, mods you have, mods for adults, and saved filters")}
        onClick={(e) => setMenu(menu?.kind === "filters" ? null : { el: e.currentTarget, kind: "filters" })}>
        {savedNow ? savedNow.name : t("Filters")}{hidden_n > 0 && !savedNow && <span className="chip-n">{hidden_n}</span>}
      </Button>
      {pull.on
        ? <Button className="gbb-surprise" variant="secondary" icon="gem" busy={pull.busy} title={t("{tip} (right-click for more)", { tip: pull.tip })}
          onClick={pull.run} onContextMenu={surpriseMenu}>{pull.word}</Button>
        : <IconButton className="gbb-surprise" icon="dice" label={t("Surprise me: open a mod you don't have that suits your library (right-click for more)")}
          onClick={surprise} onContextMenu={surpriseMenu} />}
      {embedded && <IconButton className="gbb-expand" icon="expand" label={t("Open the full browser (keeps these filters)")} onClick={expand} />}
    </div>
  );

  return (
    <>
    {header?.(controls)}
    <div className={`gbb${embedded ? " is-embedded" : ""}`}>
      {!header && controls}

      {!embedded && !fixedChar && !fixedKind && (
        <CharRow game={game} chars={chars} value={f.character} all={!f.character && !f.category} onChange={pickChar} expanded={charsOpen} onExpanded={setCharsOpen} here={seen} hereNow={seenNow} />
      )}

      {(chips.length > 0 || canSave || charHit) && (
        <div className="gbb-chips" aria-label={t("Active filters")}>
          {charHit && (
            <Button size="sm" variant="secondary" icon="characters" title={t("Clear the search and list {name}'s mods", { name: charHit.name })}
              onClick={() => { setClearText((n) => n + 1); set({ character: charHit.name, search: "" }); }}>{t("Show only {name}", { name: charHit.name })}</Button>
          )}
          {chips.map((c) => (
            <span key={c.key} className="chip on gbb-fchip">
              {c.img ? <LazyImg className="chip-img" src={c.img} alt="" /> : c.icon && <Icon name={c.icon} />}
              <span className="chip-t">{c.label}</span>
              <button type="button" className="gbb-fchip-x" aria-label={t("Remove {name}", { name: c.label })} title={t("Remove this filter")} onClick={c.clear}><Icon name="x" /></button>
            </span>
          ))}
          {mine > 0 && <Button size="sm" variant="ghost" icon="mods" className="gbb-clear" onClick={() => go({ view: "library", character: f.character! })}
            title={t("Open {name}'s page", { name: f.character! })}>{tn(mine, "Your {n} {name} mod", "Your {n} {name} mods", { name: f.character! })}</Button>}
          {chips.length > 1 && <Button size="sm" variant="ghost" icon="x" className="gbb-clear" onClick={clearAll} title={t("Remove every filter")}>{t("Clear all")}</Button>}
          {canSave && (
            <Button size="sm" variant="ghost" icon="pin" className="gbb-clear" onClick={() => saveFilters(game, where, true)}
              title={t("Saved filters are listed under Filters")}>{t("Save filters")}</Button>
          )}
        </div>
      )}

      {full && <IsThis game={game} search={search} />}

      {/* the main listing only: a search or a filter hides it */}
      {full && !search && !character && !f.category && !f.kind && !f.followed && !f.hq && !f.hideInstalled && !showHidden && (
        <Banner game={game} gbId={gs.gamebananaId} onRetry={() => { if (pages.error) pages.retry(); }} />
      )}

      <div ref={list}>
        {pages.error && !items.length && !pinned.length ? (
          <Empty icon="warn" title={t("Couldn't load GameBanana")} actions={<Button icon="refresh" onClick={pages.retry}>{t("Try again")}</Button>}>{pages.error}</Empty>
        ) : isEmpty ? (
          <Empty icon="browse" title={noFollows ? t("You don't follow anyone yet") : search ? t("Nothing found for \"{search}\"", { search }) : t("No mods here")}
            actions={narrowed.length || filteredOut > 0 ? <>
              {blame.map((c) => <Button key={c.key} icon="x" title={t("Remove this filter")} onClick={c.clear}>{c.label}</Button>)}
              {narrowed.length > 1 && <Button variant="ghost" onClick={clearAll} title={t("Remove every filter")}>{t("Clear filters")}</Button>}
              {!showHidden && [...pages.pinned, ...pages.items].some((c) => hidden.includes(c.id)) && (
                <Button icon="eye" title={t("Show the mods you picked Not interested on")} onClick={() => setShowHidden(true)}>{t("Show mods you hid")}</Button>
              )}
              {!!out?.by.has("blocked") && <Button icon="block" title={t("Settings, Creators")} onClick={() => go({ view: "settings", section: "set-creators-blocked" })}>{t("Blocked creators")}</Button>}
              {!!out?.adults && <Button icon="eye" title={t("Settings, GameBanana")} onClick={() => go({ view: "settings", section: "set-nsfw" })}>{t("Mods for adults")}</Button>}
            </> : undefined}>{emptyText}</Empty>
        ) : waiting && !items.length && !pinned.length ? (
          <Waiting what={t("Asking GameBanana for mods")}>
            <WaitTip />
            <div ref={gridRef} className="cards gb-grid" aria-hidden="true">
              {Array.from({ length: embedded ? cap : 12 }, (_, i) => <CardSkeleton key={`s${i}`} />)}
            </div>
          </Waiting>
        ) : (
          <div ref={gridRef} className="cards gb-grid" aria-busy={waiting} onKeyDown={(e) => moveInGrid(e, e.currentTarget, ".gb-card")}>
            {pinned.map((m) => <ModCard key={`p${m.id}`} game={game} mod={m} lib={lib} nsfw={view(m)} prio />)}
            {items.map((m, i) => <ModCard key={m.id} game={game} mod={m} lib={lib} nsfw={view(m)} prio={!!(m.submitter && creators[String(m.submitter.id)]?.prio)} hint={installHint && i === 0 && !pinned.length} />)}
            {waiting && Array.from({ length: embedded ? Math.max(0, cap - pinned.length - items.length) : 6 }, (_, i) => <CardSkeleton key={`s${i}`} />)}
          </div>
        )}
        <div ref={sentinel} className="gb-sentinel" aria-hidden="true" />
        {hasMore && (items.length > 0 || pinned.length > 0) && (
          <div className="gb-more">
            {embedded ? <Button variant="ghost" iconRight="chevron" onClick={expand} title={t("Open the full browser (keeps these filters)")}>{t("More in Browse")}</Button>
              : pages.error && ready.length <= limit ? <Button icon="refresh" onClick={pages.retry}>{t("Couldn't load more. Try again")}</Button>
              : <Button variant="ghost" busy={waiting} onClick={showMore}>{t("Load more")}</Button>}
          </div>
        )}
        {f.hq && pages.dropped > 0 && (items.length > 0 || pinned.length > 0) && (
          <p className="hint gbb-note">{tn(pages.dropped, "Trending left out {n} mod.", "Trending left out {n} mods.")} <button type="button" className="link-btn" onClick={() => set({ hq: false })} title={t("Turn off Trending")}>{t("Show them")}</button></p>
        )}
      </div>

      {menu?.kind === "filters" && (
        <Popover anchor={menu.el} onClose={() => setMenu(null)} label={t("Filters")} width="24em">
          <FiltersPanel game={game} f={f} set={set} cats={fixedChar || fixedKind ? [] : cats ?? []} fixedKind={!!fixedKind} nsfw={nsfw} following={subIds.length > 0} banner={full}
            hiddenCount={hidden.length} showHidden={showHidden} onShowHidden={setShowHidden} startOnHidden={menu.hidden}
            onFollowed={toggleFollowed} onClear={narrowed.length || showHidden ? clearAll : null} onPick={() => setMenu(null)} where={where} />
        </Popover>
      )}
      {menu?.kind === "sort" && (
        <Popover anchor={menu.el} onClose={() => setMenu(null)} label={t("Sort")} width="15em">
          <Menu items={SORTS.filter((s) => s.value !== "relevance" || f.search).map((s) => ({
            label: s.label, hint: s.title,
            icon: s.value === f.sort ? "check" : undefined, onClick: () => { set({ sort: s.value }); setMenu(null); },
          }))} />
        </Popover>
      )}
    </div>
    </>
  );
}

const NO_CHARS: Cat[] = [];

/** One thing that narrows the list. */
interface Narrow { key: string; label: string; icon?: Parameters<typeof Chip>[0]["icon"]; img?: string | null; bar?: boolean; clear: () => void }

/** Why a card is left out of the grid. */
type LeftOut = "blocked" | "hid" | "adults" | "have" | "types";
/** "3 for adults", "1 from creators you blocked": one part of the hidden-mods line. */
function leftOutText(why: LeftOut, n: number): string {
  switch (why) {
    case "blocked": return tn(n, "{n} from creators you blocked", "{n} from creators you blocked");
    case "hid": return tn(n, "{n} you hid", "{n} you hid");
    case "adults": return tn(n, "{n} for adults", "{n} for adults");
    case "have": return tn(n, "{n} you have", "{n} you have");
    case "types": return tn(n, "{n} of other types", "{n} of other types");
  }
}

/** The search box. What's typed stays in here, so typing doesn't redraw the grid: it reaches the filter once typing
 *  pauses (350 ms), or on Enter. It follows the filter when a search comes from elsewhere, and empties when `clear`
 *  changes. A link opens instead, at once when it is pasted, and leaves the box empty. */
function BrowseSearch({ search, set, clear, placeholder, firstCard }: {
  search: string; set: (p: Partial<BrowseFilters>) => void; clear: number; placeholder: string; firstCard: () => void;
}) {
  const [text, setText] = useState(search);
  useEffect(() => { setText(search); }, [search]);
  const cleared = useRef(clear);
  useEffect(() => { if (cleared.current !== clear) { cleared.current = clear; setText(""); } }, [clear]);
  const follow = (link: SearchLink) => { setText(""); pressed("link", link.open); };
  useEffect(() => {
    if (text.trim() === search) return;
    const link = linkInSearch(text);
    // one typed by hand may still miss its end, and one that opens nothing here waits for Enter
    const timer = window.setTimeout(() => { if (!link) set({ search: text.trim() }); else if (!link.hint) follow(link); }, link ? 1200 : 350);
    return () => window.clearTimeout(timer);
  }, [text, search, set]);
  const change = (now: string) => {
    const link = isPaste(text, now) ? linkInSearch(now) : null;
    if (link) follow(link); else setText(now);
  };
  const enter = () => {
    const link = linkInSearch(text);
    if (link) follow(link); else if (text.trim() === (search ?? "")) firstCard(); else set({ search: text.trim() });
  };
  return <SearchField className="gbb-search" value={text} onChange={change} placeholder={placeholder} onEnter={enter} onDown={firstCard} />;
}



/** Everything past sort and Trending, in one popover: type, category, two switches, mods for adults and saved
 *  sets. Each pick applies at once and leaves it open, so several can be set in a row. */
function FiltersPanel({ game, f, set, cats, nsfw, following, banner, hiddenCount, showHidden, onShowHidden, startOnHidden, onFollowed, onClear, onPick, fixedKind, where }: {
  game: GameId; where: BrowseWhere; f: BrowseFilters; set: (p: Partial<BrowseFilters>) => void; cats: Cat[]; nsfw: NsfwMode; following: boolean;
  /** The page is one type of mod: no Type choice. */
  fixedKind?: boolean;
  /** Show the banner's switch (the full Browse page has the banner). */
  banner: boolean;
  /** Mods hidden with Not interested, and whether they show for now. */
  hiddenCount: number; showHidden: boolean; onShowHidden: (v: boolean) => void;
  /** Open with the list of hidden mods showing and focus on its first mod (an Undo toast's link). */
  startOnHidden?: boolean;
  onFollowed: () => void; onClear: (() => void) | null; onPick: () => void;
}) {
  const [listOpen, setListOpen] = useState(!!startOnHidden);
  const adultApart = adultSetApart(nsfw, ratingChoicesPref.use());
  const root = useRef<HTMLDivElement>(null);
  // the popover puts focus on its first entry once it's placed; two frames later it moves to the hidden mods, so the
  // keyboard and controller start there
  useEffect(() => {
    if (!startOnHidden) return;
    let raf = requestAnimationFrame(() => {
      raf = requestAnimationFrame(() => {
        const hid = root.current?.querySelector<HTMLElement>(".gbb-fp-hid");
        const first = hid?.nextElementSibling?.querySelector<HTMLElement>(".gbb-saved-b") ?? hid;
        if (!first) return;
        first.scrollIntoView({ block: "nearest" });
        first.focus({ preventScroll: true });
      });
    });
    return () => cancelAnimationFrame(raf);
  }, [startOnHidden]);
  return (
    <div ref={root} className="gbb-fp">
      {!fixedKind && (
        <div className="gbb-fp-s" role="group" aria-label={t("Type")}>
          <span className="gbb-fp-h">{t("Type")}</span>
          <div className="gbb-fp-o">
            <Chip on={!f.kind} onClick={() => set({ kind: null })} title={t("Every type of mod")}>{t("All")}</Chip>
            {KINDS.map((k) => <Chip key={k.value} on={f.kind === k.value} onClick={() => set({ kind: f.kind === k.value ? null : k.value })} title={kindTitle(k, game)}>{k.label}</Chip>)}
          </div>
        </div>
      )}
      {cats.length > 0 && (
        <div className="gbb-fp-s" role="group" aria-label={t("GameBanana category")}>
          <span className="gbb-fp-h" title={t("Where the creator filed the mod on GameBanana")}>{t("GameBanana category")}</span>
          <div className="gbb-fp-o">
            <Chip on={!f.category} onClick={() => set({ category: null })} title={t("Every category")}>{t("All")}</Chip>
            {cats.filter((c) => !KINDS.some((k) => k.en.toLowerCase() === c.name.toLowerCase())).map((c) => (
              <Chip key={c.id} on={f.category?.id === c.id} onClick={() => set(f.category?.id === c.id ? { category: null } : { category: c, character: null })}
                title={t("Only mods filed under {name} on GameBanana", { name: c.name })}>{c.name}</Chip>
            ))}
          </div>
        </div>
      )}
      <div className="gbb-fp-s gbb-fp-t">
        <Toggle size="sm" checked={f.followed} onChange={onFollowed} label={t("Only creators you follow")}
          title={following ? undefined : t("Right-click a creator's name and pick Follow")} />
        <Toggle size="sm" checked={f.hideInstalled} onChange={(v) => set({ hideInstalled: v })} label={t("Hide mods you have")} />
        {banner && <BannerSwitch size="sm" label={t("Show the banner")} title={t("Trending mods and the mod of the day, shown when nothing is searched or filtered")} />}
        {(hiddenCount > 0 || showHidden) && (
          <Toggle size="sm" checked={showHidden} onChange={onShowHidden} label={t("Show mods you hid ({n})", { n: hiddenCount })} />
        )}
        {hiddenCount > 0 && (
          <>
            <Button size="sm" variant="ghost" icon="hide" iconRight={listOpen ? "up" : "down"} className="gbb-fp-hid" aria-expanded={listOpen}
              title={t("See which mods you hid with Not interested, and show them again")} onClick={() => setListOpen((v) => !v)}>{t("View hidden mods")}</Button>
            {listOpen && <HiddenMods onPick={onPick} />}
          </>
        )}
      </div>
      <div className="gbb-fp-s gbb-fp-row">
        <span className="gbb-fp-h">{t("Mods for adults")}</span>
        <AdultSwitch />
        {adultApart && (
          <button type="button" className="link-btn" title={t("Settings, GameBanana")} onClick={() => { onPick(); go({ view: "settings", section: "set-nsfw" }); }}>{t("Set by rating")}</button>
        )}
      </div>
      <div className="gbb-fp-s">
        <span className="gbb-fp-h">{t("Saved filters")}</span>
        <SavedPanel game={game} where={where} f={f} onPick={onPick} />
      </div>
      {onClear && <Button size="sm" variant="ghost" icon="x" className="gbb-fp-clear" onClick={onClear}>{t("Clear filters")}</Button>}
    </div>
  );
}

/** The Saved popover: save the filters on now, put a saved set back, rename or remove one (with Undo). */
/** One saved set. A click puts it back; on the set that's on now a slow second click or a double-click renames it,
 *  like F2 and the pencil. */
function SavedRow({ s, on, editing, onEdit, onPick, onRename, onRemove }: {
  s: { id: string; name: string; f: BrowseFilters }; on: boolean; editing: boolean; onEdit: (on: boolean) => void;
  onPick: () => void; onRename: (name: string) => void; onRemove: () => void;
}) {
  const rename = useRenameClick(on, () => onEdit(true));
  return (
    <li className={`gbb-saved-i${on ? " is-on" : ""}`} onKeyDown={(e) => {
      if (editing) return;
      if (e.key === "F2") { e.preventDefault(); onEdit(true); }
      else if (e.key === "Delete") { e.preventDefault(); onRemove(); }
    }}>
      {editing
        ? <NameField className="gbb-saved-in" value={s.name} label={t("New name")} onDone={(n) => { onEdit(false); if (n) onRename(n); }} />
        : (
          <button type="button" className="gbb-saved-b" {...rename}
            title={on ? t("On now. Double-click to rename (F2)") : s.name === describe(s.f) || s.name === describe(s.f, true) ? undefined : t("Puts back: {filters}", { filters: describe(s.f, true) })}
            onClick={(e) => { rename.onClick(e); if (!on) onPick(); }}>
            <Icon name={on ? "check" : "pin"} /><span>{s.name}</span>
          </button>
        )}
      <IconButton size="sm" icon="edit" label={t("Rename (F2)")} onClick={() => onEdit(true)} />
      <IconButton size="sm" icon="x" label={t("Remove (Del). Ctrl+Z brings it back")} onClick={onRemove} />
    </li>
  );
}

function SavedPanel({ game, where, f, onPick }: { game: GameId; where: BrowseWhere; f: BrowseFilters; onPick: () => void }) {
  const list = useSavedFilters(game);
  const cur = matching(list, f);
  const [edit, setEdit] = useState<string | null>(null);
  return (
    <div className="gbb-saved">
      <Button size="sm" variant="secondary" icon="plus" disabled={isPlain(f) || !!cur} onClick={() => saveFilters(game, where)}
        title={cur ? t("These are saved as \"{name}\"", { name: cur.name }) : isPlain(f) ? t("Pick some filters first") : t("Save as \"{name}\"", { name: describe(f) })}>{t("Save these filters")}</Button>
      {list.length > 0 && (
          <ul className="gbb-saved-l">
            {list.map((s) => (
              <SavedRow key={s.id} s={s} on={cur?.id === s.id} editing={edit === s.id} onEdit={(v) => setEdit(v ? s.id : null)}
                onPick={() => { applySaved(game, where, s); onPick(); }} onRename={(n) => renameSaved(game, s.id, n)} onRemove={() => removeSaved(game, s.id)} />
            ))}
          </ul>
        )}
    </div>
  );
}
