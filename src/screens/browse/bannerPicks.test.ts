// Tests for the banner's picks: the list file, the pick of the day, how the sources' slides merge, and that the
// banner loads once a game whatever the settings do (the "Asking GameBanana for trending mods" hang).
import { afterEach, describe, expect, it, vi } from "vitest";
import { bannerFeeds, bannerSlides, dayOrder, mergeSlides, pickOfDay, readPicks, trendSlides, type BannerContext, type BannerSlide, type BannerSource } from "./bannerPicks";
import { adultName, adultView, noteRatings } from "../../lib/adult";
import type { GbCard } from "../../lib/gamebanana";

describe("readPicks", () => {
  it("takes ids and { id, note } per game and leaves out the rest", () => {
    expect(readPicks({ zzz: [745890, { id: 742677, note: " Toggles " }, { id: "x" }, -3, 1.5], gi: "nope", hsr: [] }))
      .toEqual({ zzz: [{ id: 745890 }, { id: 742677, note: "Toggles" }], hsr: [] });
    expect(readPicks(null)).toEqual({});
    expect(readPicks([1, 2])).toEqual({});
  });
});

describe("pickOfDay", () => {
  it("stays the same all day and goes round the list in order", () => {
    const list = ["a", "b", "c"];
    const today = pickOfDay(list, "2026-11-30");
    expect(pickOfDay(list, "2026-11-30")).toBe(today);
    const days = ["2026-11-30", "2026-12-01", "2026-12-02", "2026-12-03"].map((d) => pickOfDay(list, d));
    expect(new Set(days.slice(0, 3)).size).toBe(3);
    expect(days[3]).toBe(days[0]);
    expect(pickOfDay([], "2026-11-30")).toBeNull();
  });

  it("orders the list from the day's one, so the next best is the next day's", () => {
    const list = ["a", "b", "c"];
    const order = dayOrder(list, "2026-11-30");
    expect(order[0]).toBe(pickOfDay(list, "2026-11-30"));
    expect(order[1]).toBe(pickOfDay(list, "2026-12-01"));
    expect([...order].sort()).toEqual(list);
    expect(dayOrder([], "2026-11-30")).toEqual([]);
  });
});

describe("adultName", () => {
  it("catches adult words as whole words only", () => {
    expect(adultName("Jane Doe NSFW")).toBe(true);
    expect(adultName("Burnice (Nude)")).toBe(true);
    expect(adultName("R18 version")).toBe(true);
    expect(adultName("Swimsuit [18+]")).toBe(true);
    expect(adultName("Sexy Maid Outfit")).toBe(true);
    expect(adultName("Shiori Novella Phoenix")).toBe(false);
    expect(adultName("Assassin outfit")).toBe(false);
    expect(adultName("Nudelholz bakery")).toBe(false);
  });
});

const card = (id: number): GbCard => ({
  id, name: `mod ${id}`, url: "", image: null, submitter: null, category: null, character: null,
  likes: 0, views: 0, downloads: null, added: 0, updated: 0, nsfw: false, version: null,
});
const slide = (id: number, daily = false): BannerSlide => ({ card: card(id), tag: "", icon: "gift", why: "", daily });

describe("mergeSlides", () => {
  it("puts trending mods first, then one mod of the day, each mod once", () => {
    const trending = [slide(3), slide(4), slide(3)];
    expect(mergeSlides([trending, [slide(1, true)]]).map((s) => [s.card.id, !!s.daily])).toEqual([[3, false], [4, false], [1, true]]);
    // the first mod of the day counts
    expect(mergeSlides([trending, [slide(1, true), slide(2, true)]]).map((s) => s.card.id)).toEqual([3, 4, 1]);
    // a mod of the day that is trending shows once, as trending
    expect(mergeSlides([trending, [slide(4, true)]]).map((s) => [s.card.id, !!s.daily])).toEqual([[3, false], [4, false]]);
    expect(mergeSlides([null, [slide(1, true)]]).map((s) => s.card.id)).toEqual([1]);
  });

  it("shows what is for new players in place of the trending ones", () => {
    const first = [{ ...slide(8), instead: true }, { ...slide(9), instead: true }];
    expect(mergeSlides([first, [slide(3), slide(4)], [slide(1, true)]]).map((s) => s.card.id)).toEqual([8, 9, 1]);
    expect(mergeSlides([[], [slide(3), slide(4)], null]).map((s) => s.card.id)).toEqual([3, 4]);
  });

  it("keeps the mod of the day when there are more slides than fit", () => {
    const trending = [slide(3), slide(4), slide(5)];
    expect(mergeSlides([trending, [slide(1, true)]], 3).map((s) => s.card.id)).toEqual([3, 4, 1]);
    expect(mergeSlides([trending, null], 2).map((s) => s.card.id)).toEqual([3, 4]);
  });
});

/** A source that answers when the test says, counting how often it's asked. */
function heldSource(kept?: BannerSlide[]) {
  const answers: Array<{ ok: (s: BannerSlide[]) => void; fail: (e: Error) => void }> = [];
  const asked = vi.fn();
  const source: BannerSource = {
    awaited: true,
    kept: kept ? () => kept : undefined,
    load: () => { asked(); return new Promise((ok, fail) => { answers.push({ ok, fail }); }); },
    pick: trendSlides,
  };
  return { source, asked, answers };
}
const ctxWith = (view: BannerContext["view"]): BannerContext => ({ game: "zzz", gbId: 19567, view, shown: (c) => view(c) !== "hide", installed: () => false });
const flush = async () => { for (let i = 0; i < 6; i++) await Promise.resolve(); };
const ids = (r: { slides: BannerSlide[] | null }) => r.slides?.map((s) => s.card.id) ?? null;

describe("banner loading", () => {
  afterEach(() => { vi.useRealTimers(); });

  it("doesn't ask GameBanana again when a mod's ratings come in", async () => {
    const { source, asked, answers } = heldSource();
    const feeds = bannerFeeds([source]);
    // mods for adults hidden: a rating for adults that comes in hides that mod (lib/adult.ts, as useAdult gives it)
    let ctx = ctxWith((c) => adultView(c, "hide", {}));
    feeds.open("zzz", 19567, () => ctx);
    expect(bannerSlides(feeds.get("zzz", 19567), ctx, [source])).toEqual({ slides: null, error: null });
    // while GameBanana is asked, the cards below learn a rating: the screen draws again with a new view, and even
    // opening the feed again doesn't start the load over
    noteRatings(900002, ["sa"]);
    ctx = ctxWith((c) => adultView(c, "hide", {}));
    feeds.open("zzz", 19567, () => ctx);
    answers[0]!.ok([slide(900001), slide(900002), slide(900003)]);
    await flush();
    expect(asked).toHaveBeenCalledTimes(1);
    expect(ids(bannerSlides(feeds.get("zzz", 19567), ctx, [source]))).toEqual([900001, 900003]);
    // one that comes in afterwards only picks again
    noteRatings(900003, ["nu"]);
    expect(ids(bannerSlides(feeds.get("zzz", 19567), ctx, [source]))).toEqual([900001]);
    expect(asked).toHaveBeenCalledTimes(1);
  });

  it("says GameBanana didn't answer after a while, shows a late answer, and Try again asks again keeping what came", async () => {
    vi.useFakeTimers();
    const { source, asked, answers } = heldSource();
    const feeds = bannerFeeds([source], 20_000);
    const ctx = ctxWith(() => "show");
    feeds.open("gi", 8552, () => ctx);
    vi.advanceTimersByTime(19_999);
    expect(bannerSlides(feeds.get("gi", 8552), ctx, [source])).toEqual({ slides: null, error: null });
    vi.advanceTimersByTime(1);
    expect(bannerSlides(feeds.get("gi", 8552), ctx, [source])).toEqual({ slides: [], error: "GameBanana didn't answer for 20 seconds." });
    answers[0]!.ok([slide(7)]);
    await flush();
    expect(bannerSlides(feeds.get("gi", 8552), ctx, [source])).toMatchObject({ error: null });
    expect(ids(bannerSlides(feeds.get("gi", 8552), ctx, [source]))).toEqual([7]);
    feeds.retry("gi", 8552, () => ctx);
    expect(asked).toHaveBeenCalledTimes(2);
    expect(ids(bannerSlides(feeds.get("gi", 8552), ctx, [source]))).toEqual([7]);
  });

  it("falls back on what's kept when GameBanana fails, and says why when nothing is", async () => {
    const ctx = ctxWith(() => "show");
    const bare = heldSource();
    const feeds = bannerFeeds([bare.source]);
    feeds.open("ww", 20357, () => ctx);
    bare.answers[0]!.fail(new Error("GameBanana answered with an error (503). Try again in a minute."));
    await flush();
    expect(bannerSlides(feeds.get("ww", 20357), ctx, [bare.source]).error).toMatch(/503/);
    const kept = heldSource([slide(5)]);
    const more = bannerFeeds([kept.source]);
    expect(ids(bannerSlides(more.get("hsr", 18366), ctx, [kept.source]))).toEqual([5]);
    more.open("hsr", 18366, () => ctx);
    kept.answers[0]!.fail(new Error("offline"));
    await flush();
    expect(bannerSlides(more.get("hsr", 18366), ctx, [kept.source])).toMatchObject({ error: null });
    expect(ids(bannerSlides(more.get("hsr", 18366), ctx, [kept.source]))).toEqual([5]);
  });
});
