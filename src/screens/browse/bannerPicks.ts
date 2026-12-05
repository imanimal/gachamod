// What the banner at the top of Browse shows: the mods trending on GameBanana first, then the mod of the day. Each
// source of slides is an entry in SOURCES, in the order they show; another source (a game's patch notes, a creator
// spotlight) is one more entry there.
//
// When trending leaves too few (with mods for adults hidden there may be none), the most liked mods of the last
// month and three months that pass the filters fill in, so the banner is never empty for people who hide them.
//
// The mod of the day comes from the hand-picked list, curated/picks.json (docs/picks.md), read from GitHub at most once
// a day so a push changes it without a release; until then, and offline, the copy built into the app counts. When a
// game has no pick left (none listed, gone from GameBanana, or hidden by the user's filters), the app picks one only
// from the best: an outfit among GameBanana's most liked of the last year that passes the Trending filter and has nothing for
// adults (lib/adult.ts isAdult: GameBanana's mark, its content ratings, words in its name). With none that pass, there is no mod of the day.
// Either way the date picks it, and it stays the whole day. Owner: BROWSE area.
import { useEffect, useState } from "react";
import type { GameId } from "../../lib/api";
import { filterHq, isAbort, keptTopMods, modCards, modPage, topMods, type GbCard, type GbTop, type GbTopPeriod } from "../../lib/gamebanana";
import { pref, type NsfwMode } from "../../lib/prefs";
import { isAdult } from "../../lib/adult";
import type { IconName } from "../../ui/Icon";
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

interface Source {
  /** Slides from what's kept, with no request, so the banner draws at once. */
  kept?: (ctx: BannerContext) => BannerSlide[] | null;
  load: (ctx: BannerContext, signal: AbortSignal) => Promise<BannerSlide[]>;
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
export const PICKS_BRANCH = "animal/game-themes";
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
function cardsFor(game: GameId, ids: number[], signal: AbortSignal): Promise<GbCard[]> {
  const key = `${game}:${ids.join(",")}`;
  let p = pickCards.get(key);
  if (!p) {
    p = modCards(ids, signal);
    pickCards.set(key, p);
    p.catch(() => pickCards.delete(key));
  }
  return p;
}

const DAILY = t("Mod of the day");
const dayKey = (game: GameId) => `gm.motd.day.${game}`;

/** Today's hand pick for a game, or null when it has none it can show. */
async function handPick({ game, shown }: BannerContext, signal: AbortSignal): Promise<BannerSlide | null> {
  await handPicksPref.ready;
  if (!handPicksPref.get()) return null;
  const list = (await picksList())[game] ?? [];
  if (!list.length) return null;
  // mods GameBanana withholds or removed don't come back
  const cards = (await cardsFor(game, list.map((p) => p.id), signal)).filter(shown);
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

/** One read of the top mods for both sources. */
const topsNow = new Map<number, Promise<GbTop[]>>();
function tops(gbId: number, signal: AbortSignal): Promise<GbTop[]> {
  let p = topsNow.get(gbId);
  if (!p) {
    p = topMods(gbId, signal).finally(() => topsNow.delete(gbId));
    topsNow.set(gbId, p);
  }
  return p;
}

/** The day's mod when nobody picked one: an outfit with a picture from GameBanana's most liked of the last month to
 *  year, not in the trending slides, that passes the Trending filter and has nothing for adults: not GameBanana's mark, no words like
 *  "nude" in its name, and no content ratings on its page. One the user doesn't have comes first. Null when none
 *  passes. */
async function topPick(ctx: BannerContext, signal: AbortSignal): Promise<BannerSlide | null> {
  const all = await tops(ctx.gbId, signal);
  const trending = new Set(all.filter((x) => TRENDING[x.period]).map((x) => x.card.id));
  const seen = new Set<number>();
  const pool = all.filter((x) => DAILY_FROM.includes(x.period)).map((x) => x.card)
    .filter((c) => !seen.has(c.id) && (seen.add(c.id), true) && !trending.has(c.id) && !!c.image && !isAdult(c) && ctx.shown(c));
  const best = await filterHq(pool, ctx.gbId, new Set(), signal, "outfit");
  const day = localDay();
  const order = [...dayOrder(best.filter((c) => !ctx.installed(c.id)), day), ...dayOrder(best.filter((c) => ctx.installed(c.id)), day)];
  // the page has the content ratings the lists leave out
  for (const card of order.slice(0, 4)) {
    const page = await modPage(card.id, signal).catch((e) => { if (isAbort(e)) throw e; return null; });
    if (page && !isAdult(page)) {
      return { card, tag: DAILY, icon: "gift", why: t("One of GameBanana's best-liked outfits, picked for today"), daily: true };
    }
  }
  return null;
}

/** The mod of the day: the hand pick, else the best of GameBanana's top mods. Kept for the day once picked, so a
 *  change in GameBanana's lists during the day doesn't swap it. */
const daily: Source = {
  kept: ({ game, shown }) => {
    const k = readKept<{ day: string; slide: BannerSlide }>(dayKey(game));
    return k?.day === localDay() && k.slide?.card && shown(k.slide.card) ? [k.slide] : null;
  },
  load: async (ctx, signal) => {
    const kept = daily.kept!(ctx);
    if (kept) return kept;
    const slide = (await handPick(ctx, signal)) ?? (await topPick(ctx, signal));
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

/** Trending slides, then popular ones when trending leaves fewer than FILL_TO; pictures that show before blurred
 *  ones. */
function trendSlides(list: GbTop[], ctx: BannerContext): BannerSlide[] {
  const slide = (x: GbTop, from: typeof TRENDING): BannerSlide => ({ card: x.card, tag: from[x.period]!.tag, icon: "flame", why: from[x.period]!.why });
  const order = (l: GbTop[]) => l.filter((x) => ctx.shown(x.card)).sort((a, b) => Number(blurred(a.card, ctx)) - Number(blurred(b.card, ctx)));
  const trend = order(list.filter((x) => TRENDING[x.period])).map((x) => slide(x, TRENDING));
  if (trend.length >= FILL_TO) return trend;
  const seen = new Set(trend.map((s) => s.card.id));
  const popular = order(list.filter((x) => POPULAR[x.period] && !!x.card.image))
    .filter((x) => !seen.has(x.card.id) && (seen.add(x.card.id), true)).map((x) => slide(x, POPULAR));
  return [...trend, ...popular.slice(0, FILL_TO - trend.length)];
}

const trending: Source = {
  kept: (ctx) => { const k = keptTopMods(ctx.gbId); return k ? trendSlides(k, ctx) : null; },
  load: async (ctx, signal) => trendSlides(await tops(ctx.gbId, signal), ctx),
  awaited: true,
};

/** In the order they show. */
const SOURCES: Source[] = [trending, daily];

/** The slides in source order, each mod once, then one mod of the day (the first one not already shown), at most
 *  `max` with the mod of the day always among them. */
export function mergeSlides(lists: ReadonlyArray<readonly BannerSlide[] | null | undefined>, max = 7): BannerSlide[] {
  const all = lists.flatMap((l) => l ?? []);
  const seen = new Set<number>();
  const rest = all.filter((s) => !s.daily && !seen.has(s.card.id) && (seen.add(s.card.id), true));
  const daily = all.find((s) => s.daily && !seen.has(s.card.id));
  return daily ? [...rest.slice(0, max - 1), daily] : rest.slice(0, max);
}

/** The banner's slides: null while the awaited sources have nothing yet, [] when there is nothing to show. Each
 *  source's slides join as they arrive. `key` changes when what `ctx` leaves out changes (hidden mods, blocked
 *  creators, mods for adults and their ratings, the library). */
export function useBannerSlides(on: boolean, ctx: BannerContext, key: unknown): BannerSlide[] | null {
  const [lists, setLists] = useState<Array<BannerSlide[] | null>>(() => SOURCES.map((s) => s.kept?.(ctx) ?? null));
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    if (!on) return;
    const c = new AbortController();
    setFailed(false);
    setLists(SOURCES.map((s) => s.kept?.(ctx) ?? null));
    let left = SOURCES.filter((s) => s.awaited).length;
    SOURCES.forEach((s, i) => {
      s.load(ctx, c.signal).then((got) => {
        if (!c.signal.aborted) setLists((l) => l.map((x, j) => (j === i ? got : x)));
      }, (e) => {
        if (c.signal.aborted || isAbort(e)) return;
        console.warn("Browse banner:", e);
        // an awaited source that fails leaves what it kept; with nothing kept, the banner goes
        if (s.awaited && --left === 0) setFailed(true);
      });
    });
    return () => c.abort();
    // ctx's functions change with `key`
  }, [on, ctx.game, ctx.gbId, key]); // eslint-disable-line react-hooks/exhaustive-deps
  // the trending slides go first, so nothing shows until they're here (or failed): a mod of the day drawn alone would
  // move along when they arrive
  if (!failed && SOURCES.some((s, i) => s.awaited && lists[i] === null)) return null;
  return mergeSlides(lists);
}
