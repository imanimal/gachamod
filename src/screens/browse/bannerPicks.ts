// What the banner at the top of Browse shows: the mod of the day first, then a few mods trending on GameBanana.
// Each source of slides is an entry in SOURCES, in the order they count: the first source with a mod of the day gives
// it, and another source (a game's patch notes, a creator spotlight) is one more entry there.
//
// The mod of the day comes from the hand-picked list, curated/picks.json (docs/picks.md), read from GitHub at most once
// a day so a push changes it without a release; until then, and offline, the copy built into the app counts. When a
// game has no pick left (none listed, gone from GameBanana, or hidden by the user's filters), GameBanana's most liked
// mods of the last year give one. Either way the date picks it, so it stays the whole day. Owner: BROWSE area.
import { useEffect, useState } from "react";
import type { GameId } from "../../lib/api";
import { isAbort, keptTopMods, modCards, topMods, type GbCard, type GbTop, type GbTopPeriod } from "../../lib/gamebanana";
import { pref, type NsfwMode } from "../../lib/prefs";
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
  /** The mod of the day: the first source's shows, at the front. */
  daily?: boolean;
}

export interface BannerContext {
  game: GameId;
  gbId: number;
  /** Whether a mod may show at all: not hidden, not by a blocked creator, not an adult mod while those are hidden. */
  shown: (c: GbCard) => boolean;
  installed: (modId: number) => boolean;
  nsfw: NsfwMode;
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

/** One of `list` for the day: the same all day, the next one the day after, round the list in order. */
export function pickOfDay<T>(list: readonly T[], day: string): T | null {
  if (!list.length) return null;
  const [y, m, d] = day.split("-").map(Number);
  const n = Math.floor(Date.UTC(y ?? 1970, (m ?? 1) - 1, d ?? 1) / 86_400_000);
  return list[((n % list.length) + list.length) % list.length]!;
}

const blurred = (c: GbCard, nsfw: NsfwMode) => c.nsfw && nsfw === "blur";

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
const handKey = (game: GameId) => `gm.motd.today.${game}`;

const handPicked: Source = {
  // today's pick as kept, so a return to Browse shows it at once
  kept: ({ game, shown }) => {
    const k = readKept<{ day: string; slide: BannerSlide }>(handKey(game));
    return k?.day === localDay() && k.slide?.card && shown(k.slide.card) ? [k.slide] : null;
  },
  load: async ({ game, shown }, signal) => {
    await handPicksPref.ready;
    if (!handPicksPref.get()) return [];
    const list = (await picksList())[game] ?? [];
    if (!list.length) return [];
    // mods GameBanana withholds or removed don't come back
    const cards = (await cardsFor(game, list.map((p) => p.id), signal)).filter(shown);
    const card = pickOfDay(cards, localDay());
    if (!card) return [];
    const note = list.find((p) => p.id === card.id)?.note;
    const slide: BannerSlide = { card, tag: DAILY, icon: "gift", why: note ? t("Picked by animal: {note}", { note }) : t("Picked by animal"), daily: true };
    writeKept(handKey(game), { day: localDay(), slide });
    return [slide];
  },
};

// ── GameBanana's top mods ──

const TRENDING: Partial<Record<GbTopPeriod, { tag: string; why: string }>> = {
  today: { tag: t("Trending today"), why: t("One of the most liked mods added to GameBanana today") },
  week: { tag: t("Trending this week"), why: t("One of the most liked mods added to GameBanana this week") },
};
/** When nobody picked one, the mod of the day is one of these: well liked, and not brand new. */
const DAILY_FROM: readonly GbTopPeriod[] = ["month", "3month", "6month", "year"];
const topKey = (game: GameId) => `gm.gb.daypick.${game}`;

/** The day's mod from GameBanana's top mods: one the user doesn't have and can see unblurred where there is one. Kept
 *  once picked, so a change in GameBanana's lists during the day doesn't swap it. */
function topDaily(tops: GbTop[], ctx: BannerContext): GbCard | null {
  const day = localDay();
  const k = readKept<{ day: string; card: GbCard }>(topKey(ctx.game));
  if (k?.day === day && k.card && ctx.shown(k.card)) return k.card;
  const ok = tops.filter((x) => DAILY_FROM.includes(x.period)).map((x) => x.card).filter(ctx.shown);
  const fresh = ok.filter((c) => !ctx.installed(c.id));
  const from = [fresh.filter((c) => !blurred(c, ctx.nsfw)), fresh, ok].find((l) => l.length) ?? [];
  const card = pickOfDay(from, day);
  if (card) writeKept(topKey(ctx.game), { day, card });
  return card;
}

function topSlides(tops: GbTop[], ctx: BannerContext): BannerSlide[] {
  const out: BannerSlide[] = [];
  const day = topDaily(tops, ctx);
  if (day) out.push({ card: day, tag: DAILY, icon: "gift", why: t("Picked for today from GameBanana's most liked mods of the last year"), daily: true });
  // pictures that show come before blurred ones
  const trending = tops.filter((x) => TRENDING[x.period] && ctx.shown(x.card))
    .sort((a, b) => Number(blurred(a.card, ctx.nsfw)) - Number(blurred(b.card, ctx.nsfw)));
  for (const x of trending) out.push({ card: x.card, tag: TRENDING[x.period]!.tag, icon: "flame", why: TRENDING[x.period]!.why });
  return out;
}

const trending: Source = {
  kept: (ctx) => { const k = keptTopMods(ctx.gbId); return k ? topSlides(k, ctx) : null; },
  load: async (ctx, signal) => topSlides(await topMods(ctx.gbId, signal), ctx),
  awaited: true,
};

/** In the order they count. */
const SOURCES: Source[] = [handPicked, trending];

/** The slides in source order: one mod of the day (the first source's) at the front, each mod once, at most `max`. */
export function mergeSlides(lists: ReadonlyArray<readonly BannerSlide[] | null | undefined>, max = 7): BannerSlide[] {
  const all = lists.flatMap((l) => l ?? []);
  const daily = all.find((s) => s.daily);
  const seen = new Set<number>(daily ? [daily.card.id] : []);
  const rest = all.filter((s) => !s.daily && !seen.has(s.card.id) && (seen.add(s.card.id), true));
  return [...(daily ? [daily] : []), ...rest].slice(0, max);
}

/** The banner's slides: null while the awaited sources have nothing yet, [] when there is nothing to show. Each
 *  source's slides join as they arrive. `key` changes when what `ctx` leaves out changes (hidden mods, blocked
 *  creators, adult mods, the library). */
export function useBannerSlides(on: boolean, ctx: BannerContext, key: string): BannerSlide[] | null {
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
  const waiting = SOURCES.some((s, i) => s.awaited && lists[i] === null);
  const slides = mergeSlides(lists);
  if (waiting && !slides.length) return failed ? [] : null;
  return slides;
}
