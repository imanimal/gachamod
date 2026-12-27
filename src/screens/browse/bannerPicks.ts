// What the banner at the top of Browse shows: the mods trending on GameBanana first, then the mod of the day. Each
// source of slides is an entry in SOURCES, in the order they show; another source (a game's patch notes, a creator
// spotlight) is one more entry there.
//
// When trending leaves too few (with mods for adults hidden there may be none), the most liked mods of the last
// month and three months that pass the filters fill in, so the banner is never empty for people who hide them.
//
// Somebody without a mod yet gets the mods the first start offers (first/picks.ts) when everything trending is for adults:
// one large blurred picture is no first look at Browse.
//
// The mod of the day comes from the hand-picked list, curated/picks.json (docs/picks.md), read from GitHub at most once
// a day so a push changes it without a release; until then, and offline, the copy built into the app counts. When a
// game has no pick left (none listed, gone from GameBanana, or hidden by the user's filters), the app picks one only
// from the best: an outfit among GameBanana's most liked of the last year that passes the Trending filter and has nothing for
// adults (lib/adult.ts isAdult: GameBanana's mark, its content ratings, words in its name). With none that pass, there is no mod of the day.
// Either way the date picks it, and it stays the whole day.
//
// The sources load once a game (again after half an hour, or on Try again), never because a setting changed: what
// the settings leave out (a mod's ratings coming in, a mod hidden, a creator blocked) is picked from what came at each
// draw. Restarting the load on those made the banner hang on "Asking GameBanana for trending mods" while the cards
// below learned their ratings. With nothing to show after BANNER_WAIT_MS it says GameBanana didn't answer, with Try
// again. Owner: BROWSE area.
import { useCallback, useEffect, useRef, useSyncExternalStore } from "react";
import { errorText, type GameId } from "../../lib/api";
import { filterHq, keptTopMods, modCards, modPage, topMods, type GbCard, type GbTop, type GbTopPeriod } from "../../lib/gamebanana";
import { pref, type NsfwMode } from "../../lib/prefs";
import { isAdult } from "../../lib/adult";
import { allGames } from "../../lib/store";
import type { IconName } from "../../ui/Icon";
import { firstPicks, STARTERS } from "../first/picks";
import bundledPicks from "../../../curated/picks.json";
import { t } from "../../lib/i18n";

const onOff = (r: string) => (r === "1" ? true : r === "0" ? false : undefined);
/** Whether the banner shows on Browse's main listing (Settings, GameBanana, Browse; Browse's Filters; its own Not
 *  interested turns it off). */
export const bannerPref = pref<boolean>("browse.banner", true, onOff, (v) => (v ? "1" : "0"));
/** Whether the mod of the day comes from the hand-picked list, read from GitHub once a day (Settings, Fun extras and
 *  Online lookups). Off, nothing is read and GameBanana's pick shows. The key is the one the old gift button used. */
export const handPicksPref = pref<boolean>("fun.motd", true, onOff, (v) => (v ? "1" : "0"));

export interface BannerSlide {
  card: GbCard;
  /** What it is, above the name: "Mod of the day", "Trending today". */
  tag: string;
  icon: IconName;
  /** Why it's there, the tag's tip. */
  why: string;
  /** The mod of the day: one shows, after the trending mods. */
  daily?: boolean;
  /** Popular rather than trending: shows only when trending leaves fewer than FILL_TO. */
  fill?: boolean;
  /** In place of the trending ones. */
  instead?: boolean;
}

export interface BannerContext {
  game: GameId;
  gbId: number;
  /** Whether a mod may show at all: not hidden, not by a blocked creator, not an adult mod while those are hidden. */
  shown: (c: GbCard) => boolean;
  installed: (modId: number) => boolean;
  /** What the settings do with the mod: hidden, blurred or shown (lib/adult.ts). */
  view: (c: GbCard) => NsfwMode;
}

export interface BannerSource {
  /** Slides from what's kept, with no request, so the banner draws at once. */
  kept?: (game: GameId, gbId: number) => BannerSlide[] | null;
  /** Every slide it could show. `ctx` answers with the settings as they are when it's asked. */
  load: (ctx: BannerContext) => Promise<BannerSlide[]>;
  /** The ones the settings let show now, in order (the default: the ones `ctx.shown` takes). */
  pick?: (slides: BannerSlide[], ctx: BannerContext) => BannerSlide[];
  /** The banner waits for this one before it has anything to show (the others join when they arrive). */
  awaited?: boolean;
}

// ── which one today ──

/** Today where the user is: "2026-11-30". */
export function localDay(d = new Date()): string {
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

/** `list` starting at the day's one: the same all day, one further the day after, round the list in order. */
export function dayOrder<T>(list: readonly T[], day: string): T[] {
  if (!list.length) return [];
  const [y, m, d] = day.split("-").map(Number);
  const n = Math.floor(Date.UTC(y ?? 1970, (m ?? 1) - 1, d ?? 1) / 86_400_000);
  const at = ((n % list.length) + list.length) % list.length;
  return [...list.slice(at), ...list.slice(0, at)];
}

/** One of `list` for the day (dayOrder's first). */
export function pickOfDay<T>(list: readonly T[], day: string): T | null {
  return dayOrder(list, day)[0] ?? null;
}

const blurred = (c: GbCard, ctx: BannerContext) => ctx.view(c) === "blur";

function readKept<T>(key: string): T | null {
  try { return JSON.parse(localStorage.getItem(key) ?? "null") as T | null; } catch { return null; }
}
function writeKept(key: string, value: unknown) {
  try { localStorage.setItem(key, JSON.stringify(value)); } catch { /* storage full or off */ }
}

// ── the hand-picked list ──

/** The branch releases are made from: the list is read from there. */
export const PICKS_BRANCH = "main";
const PICKS_URL = `https://raw.githubusercontent.com/imanimal/gachamod/${PICKS_BRANCH}/curated/picks.json`;
const PICKS_KEY = "gm.motd.picks";
const DAY_MS = 86_400_000;

export interface Pick { id: number; note?: string }
type Picks = Record<string, Pick[]>;

/** A picks file as the app uses it: per game, mod ids (a number or { id, note }), anything else left out. */
export function readPicks(raw: unknown): Picks {
  const out: Picks = {};
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) return out;
  for (const [game, list] of Object.entries(raw as Record<string, unknown>)) {
    if (!Array.isArray(list)) continue;
    out[game] = list.flatMap((p): Pick[] => {
      if (typeof p === "number" && Number.isInteger(p) && p > 0) return [{ id: p }];
      const o = p && typeof p === "object" ? (p as { id?: unknown; note?: unknown }) : null;
      if (!o || typeof o.id !== "number" || !Number.isInteger(o.id) || o.id <= 0) return [];
      return [typeof o.note === "string" && o.note.trim() ? { id: o.id, note: o.note.trim() } : { id: o.id }];
    });
  }
  return out;
}

const BUNDLED = readPicks(bundledPicks);
let reading: Promise<Picks> | null = null;
/** When a read last failed: the next try waits an hour, so offline Browse visits don't each ask again. */
let failedAt = 0;

/** The list as last read (a day at most), else the built-in copy. */
function keptPicks(): { at: number; picks: Picks } | null {
  const k = readKept<{ at: number; picks: unknown }>(PICKS_KEY);
  return k && typeof k.at === "number" ? { at: k.at, picks: readPicks(k.picks) } : null;
}

/** The hand-picked list: read from GitHub once a day, while Mod of the day isn't turned off (Settings, Fun extras or
 *  Online lookups); the last one read or the built-in copy otherwise. */
function picksList(): Promise<Picks> {
  const k = keptPicks();
  if (k && Date.now() - k.at < DAY_MS) return Promise.resolve(k.picks);
  if (Date.now() - failedAt < 3_600_000) return Promise.resolve(k?.picks ?? BUNDLED);
  return reading ??= handPicksPref.ready
    .then(async () => {
      if (!handPicksPref.get()) return k?.picks ?? BUNDLED;
      const r = await fetch(PICKS_URL, { headers: { Accept: "application/json" }, signal: AbortSignal.timeout(10_000) });
      if (!r.ok) throw new Error(`picks: ${r.status}`);
      const picks = readPicks(await r.json());
      writeKept(PICKS_KEY, { at: Date.now(), picks });
      return picks;
    })
    .catch((e) => { failedAt = Date.now(); console.warn("Hand-picked mods:", e); return k?.picks ?? BUNDLED; })
    .finally(() => { reading = null; });
}

/** Cards for a game's picks, kept for the session (one Mod/Multi request). */
const pickCards = new Map<string, Promise<GbCard[]>>();
function cardsFor(game: GameId, ids: number[]): Promise<GbCard[]> {
  const key = `${game}:${ids.join(",")}`;
  let p = pickCards.get(key);
  if (!p) {
    p = modCards(ids);
    pickCards.set(key, p);
    p.catch(() => pickCards.delete(key));
  }
  return p;
}

const DAILY = t("Mod of the day");
const dayKey = (game: GameId) => `gm.motd.day.${game}`;

/** Today's hand pick for a game, or null when it has none it can show. */
async function handPick({ game, shown }: BannerContext): Promise<BannerSlide | null> {
  await handPicksPref.ready;
  if (!handPicksPref.get()) return null;
  const list = (await picksList())[game] ?? [];
  if (!list.length) return null;
  // mods GameBanana withholds or removed don't come back
  const cards = (await cardsFor(game, list.map((p) => p.id))).filter(shown);
  const card = pickOfDay(cards, localDay());
  if (!card) return null;
  const note = list.find((p) => p.id === card.id)?.note;
  return { card, tag: DAILY, icon: "gift", why: note ? t("Picked by animal: {note}", { note }) : t("Picked by animal"), daily: true };
}

// ── GameBanana's top mods ──

const TRENDING: Partial<Record<GbTopPeriod, { tag: string; why: string }>> = {
  today: { tag: t("Trending today"), why: t("One of the most liked mods added to GameBanana today") },
  week: { tag: t("Trending this week"), why: t("One of the most liked mods added to GameBanana this week") },
};
/** The spans a mod of the day is picked from when nobody picked one: well liked, not brand new, made for a game
 *  version close to this one. */
const DAILY_FROM: readonly GbTopPeriod[] = ["month", "3month", "6month", "year"];

/** One read of the top mods for both sources. Nothing cancels it, so a banner that goes away half way leaves it for
 *  the next one; one still out after BANNER_WAIT_MS (Try again) is asked again. */
const topsNow = new Map<number, { at: number; p: Promise<GbTop[]> }>();
function tops(gbId: number): Promise<GbTop[]> {
  const now = topsNow.get(gbId);
  if (now && Date.now() - now.at < BANNER_WAIT_MS) return now.p;
  const p = topMods(gbId).finally(() => { if (topsNow.get(gbId)?.p === p) topsNow.delete(gbId); });
  topsNow.set(gbId, { at: Date.now(), p });
  return p;
}

/** The day's mod when nobody picked one: an outfit with a picture from GameBanana's most liked of the last month to
 *  year, not in the trending slides, that passes the Trending filter and has nothing for adults: not GameBanana's mark, no words like
 *  "nude" in its name, and no content ratings on its page. One the user doesn't have comes first. Null when none
 *  passes. */
async function topPick(ctx: BannerContext): Promise<BannerSlide | null> {
  const all = await tops(ctx.gbId);
  const trending = new Set(all.filter((x) => TRENDING[x.period]).map((x) => x.card.id));
  const seen = new Set<number>();
  const pool = all.filter((x) => DAILY_FROM.includes(x.period)).map((x) => x.card)
    .filter((c) => !seen.has(c.id) && (seen.add(c.id), true) && !trending.has(c.id) && !!c.image && !isAdult(c) && ctx.shown(c));
  const best = await filterHq(pool, ctx.gbId, new Set(), undefined, "outfit");
  const day = localDay();
  const order = [...dayOrder(best.filter((c) => !ctx.installed(c.id)), day), ...dayOrder(best.filter((c) => ctx.installed(c.id)), day)];
  // the page has the content ratings the lists leave out
  for (const card of order.slice(0, 4)) {
    const page = await modPage(card.id).catch(() => null);
    if (page && !isAdult(page)) {
      return { card, tag: DAILY, icon: "gift", why: t("One of GameBanana's best-liked outfits, picked for today"), daily: true };
    }
  }
  return null;
}

/** The mod of the day: the hand pick, else the best of GameBanana's top mods. Kept for the day once picked, so a
 *  change in GameBanana's lists during the day doesn't swap it. */
const daily: BannerSource = {
  kept: (game) => {
    const k = readKept<{ day: string; slide: BannerSlide }>(dayKey(game));
    return k?.day === localDay() && k.slide?.card ? [k.slide] : null;
  },
  load: async (ctx) => {
    const kept = daily.kept!(ctx.game, ctx.gbId)?.filter((s) => ctx.shown(s.card));
    if (kept?.length) return kept;
    const slide = (await handPick(ctx)) ?? (await topPick(ctx));
    if (slide) writeKept(dayKey(ctx.game), { day: localDay(), slide });
    return slide ? [slide] : [];
  },
};

const POPULAR: Partial<Record<GbTopPeriod, { tag: string; why: string }>> = {
  month: { tag: t("Popular this month"), why: t("One of the most liked mods added to GameBanana this month") },
  "3month": { tag: t("Popular lately"), why: t("One of the most liked mods added to GameBanana in the last three months") },
};
/** Fewer trending slides than this and popular ones fill in. */
const FILL_TO = 4;

/** The top mods as slides: the trending ones, and the popular ones with a picture to fill in (`fill`). */
function topSlides(list: GbTop[]): BannerSlide[] {
  return list.flatMap((x): BannerSlide[] => {
    const trend = TRENDING[x.period], popular = POPULAR[x.period];
    if (trend) return [{ card: x.card, tag: trend.tag, icon: "flame", why: trend.why }];
    return popular && x.card.image ? [{ card: x.card, tag: popular.tag, icon: "flame", why: popular.why, fill: true }] : [];
  });
}

/** Trending slides, then popular ones when trending leaves fewer than FILL_TO; pictures that show before blurred
 *  ones. */
export function trendSlides(slides: BannerSlide[], ctx: BannerContext): BannerSlide[] {
  const order = (l: BannerSlide[]) => l.filter((s) => ctx.shown(s.card)).sort((a, b) => Number(blurred(a.card, ctx)) - Number(blurred(b.card, ctx)));
  const trend = order(slides.filter((s) => !s.fill));
  if (trend.length >= FILL_TO) return trend;
  const seen = new Set(trend.map((s) => s.card.id));
  const popular = order(slides.filter((s) => s.fill)).filter((s) => !seen.has(s.card.id) && (seen.add(s.card.id), true));
  return [...trend, ...popular.slice(0, FILL_TO - trend.length)];
}

const trending: BannerSource = {
  kept: (_, gbId) => { const k = keptTopMods(gbId); return k ? topSlides(k) : null; },
  load: async (ctx) => topSlides(await tops(ctx.gbId)),
  pick: trendSlides,
  awaited: true,
};

const hasSome = (game: GameId) => !!allGames().find((g) => g.id === game)?.modCount;
const forNew: BannerSource = {
  kept: (game) => (hasSome(game) ? [] : null),
  load: async (ctx) => {
    if (hasSome(ctx.game) || topSlides(await tops(ctx.gbId).catch(() => [])).some((s) => ctx.view(s.card) === "show")) return [];
    const list = await firstPicks(ctx.game, STARTERS, AbortSignal.timeout(BANNER_WAIT_MS)).catch(() => []);
    return list.map((mod) => ({ card: mod, tag: t("Mods people like"), icon: "heart", why: t("A good one to start with"), instead: true }));
  },
  awaited: true,
};

/** In the order they show. */
const SOURCES: BannerSource[] = [forNew, trending, daily];

/** The slides in source order, each mod once, then one mod of the day (the first one not already shown), at most
 *  `max` with the mod of the day always among them. */
export function mergeSlides(lists: ReadonlyArray<readonly BannerSlide[] | null | undefined>, max = 7): BannerSlide[] {
  const all = lists.flatMap((l) => l ?? []), instead = all.some((s) => s.instead);
  const seen = new Set<number>();
  const rest = all.filter((s) => !s.daily && (s.instead || !instead) && !seen.has(s.card.id) && (seen.add(s.card.id), true));
  const daily = all.find((s) => s.daily && !seen.has(s.card.id));
  return daily ? [...rest.slice(0, max - 1), daily] : rest.slice(0, max);
}

// ── loading: once a game, whatever the settings do ──

/** How long the banner waits for GameBanana before it says GameBanana didn't answer, with Try again. An answer that
 *  comes later still shows. */
export const BANNER_WAIT_MS = 20_000;
/** A banner shown again after this long asks again (lib/gamebanana.ts keeps the top mods as long). */
const FRESH_MS = 30 * 60_000;

/** What the sources sent for one game. */
export interface BannerFeed {
  /** Each source's slides as they came, before the settings pick (null: nothing yet). */
  lists: ReadonlyArray<BannerSlide[] | null>;
  /** Why an awaited source has nothing: it failed, or GameBanana didn't answer in BANNER_WAIT_MS. */
  error: string | null;
}

interface Feed { state: BannerFeed; subs: Set<() => void>; ctx: () => BannerContext; at: number; loads: number; running: boolean }

/** The loads of every game's banner, kept for the session. `open` loads a game's sources unless they're loading or
 *  loaded in the last FRESH_MS; `retry` loads them again. A load keeps what came before until the new answer is in,
 *  and nothing cancels it. */
export function bannerFeeds(sources: readonly BannerSource[] = SOURCES, wait = BANNER_WAIT_MS) {
  const feeds = new Map<string, Feed>();
  const feedOf = (game: GameId, gbId: number): Feed => {
    const key = `${game}|${gbId}`;
    let f = feeds.get(key);
    if (!f) {
      const lists = sources.map((s) => s.kept?.(game, gbId) ?? null);
      f = { state: { lists, error: null }, subs: new Set(), ctx: () => { throw new Error("banner not open"); }, at: 0, loads: 0, running: false };
      feeds.set(key, f);
    }
    return f;
  };
  const set = (f: Feed, next: Partial<BannerFeed>) => { f.state = { ...f.state, ...next }; f.subs.forEach((s) => s()); };
  const missing = (f: Feed) => sources.some((s, i) => s.awaited && f.state.lists[i] === null);

  function load(f: Feed, game: GameId, gbId: number) {
    const n = ++f.loads;
    f.at = Date.now();
    f.running = true;
    // the sources ask the settings as they are when they need them, through the banner that opened the feed last
    const live: BannerContext = { game, gbId, shown: (c) => f.ctx().shown(c), installed: (id) => f.ctx().installed(id), view: (c) => f.ctx().view(c) };
    if (f.state.error) set(f, { error: null });
    const timer = setTimeout(() => { if (n === f.loads && missing(f)) set(f, { error: t("GameBanana didn't answer for {n} seconds.", { n: String(wait / 1000) }) }); }, wait);
    let left = sources.length;
    sources.forEach((s, i) => {
      s.load(live).then((got) => {
        const lists = f.state.lists.map((x, j) => (j === i ? got : x));
        set(f, { lists, error: sources.some((o, j) => o.awaited && lists[j] === null) ? f.state.error : null });
      }, (e) => {
        console.warn("Browse banner:", e);
        // an awaited source that fails leaves what it kept; with nothing kept, the banner says why
        if (s.awaited && f.state.lists[i] === null) set(f, { error: errorText(e) });
      }).finally(() => {
        if (--left || n !== f.loads) return;
        clearTimeout(timer);
        f.running = false;
      });
    });
  }

  return {
    get: (game: GameId, gbId: number): BannerFeed => feedOf(game, gbId).state,
    subscribe: (game: GameId, gbId: number, cb: () => void) => {
      const f = feedOf(game, gbId);
      f.subs.add(cb);
      return () => { f.subs.delete(cb); };
    },
    /** A banner showing `game`: loads unless that's under way or done lately. `ctx` gives its settings now. */
    open: (game: GameId, gbId: number, ctx: () => BannerContext) => {
      const f = feedOf(game, gbId);
      f.ctx = ctx;
      if (!f.running && Date.now() - f.at > FRESH_MS) load(f, game, gbId);
    },
    /** Try again: loads now, even while an earlier load still waits on GameBanana. */
    retry: (game: GameId, gbId: number, ctx: () => BannerContext) => {
      const f = feedOf(game, gbId);
      f.ctx = ctx;
      load(f, game, gbId);
    },
  };
}

const shownOnly = (slides: BannerSlide[], ctx: BannerContext) => slides.filter((s) => ctx.shown(s.card));

/** The slides the settings let show from what came: null while an awaited source has nothing yet, [] when nothing
 *  passes. `error` only when there's nothing to show because of it. */
export function bannerSlides(feed: BannerFeed, ctx: BannerContext, sources: readonly BannerSource[] = SOURCES): { slides: BannerSlide[] | null; error: string | null } {
  if (!feed.error && sources.some((s, i) => s.awaited && feed.lists[i] === null)) return { slides: null, error: null };
  const slides = mergeSlides(feed.lists.map((l, i) => l && (sources[i]?.pick ?? shownOnly)(l, ctx)));
  return { slides, error: slides.length ? null : feed.error };
}

const feeds = bannerFeeds();

/** The banner's slides (bannerSlides) and Try again. Loads once a game: `ctx` changing (a mod's ratings coming in, a
 *  mod hidden, a creator blocked, an install) only picks again from what came. */
export function useBannerSlides(on: boolean, ctx: BannerContext): { slides: BannerSlide[] | null; error: string | null; retry: () => void } {
  const latest = useRef(ctx);
  latest.current = ctx;
  const { game, gbId } = ctx;
  const sub = useCallback((cb: () => void) => feeds.subscribe(game, gbId, cb), [game, gbId]);
  const feed = useSyncExternalStore(sub, () => feeds.get(game, gbId));
  useEffect(() => { if (on) feeds.open(game, gbId, () => latest.current); }, [on, game, gbId]);
  const retry = useCallback(() => feeds.retry(game, gbId, () => latest.current), [game, gbId]);
  return { ...bannerSlides(feed, ctx), retry };
}
