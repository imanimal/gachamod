// Tests for the banner's picks: the list file, the pick of the day and how the sources' slides merge.
import { describe, expect, it } from "vitest";
import { dayOrder, mergeSlides, pickOfDay, readPicks, type BannerSlide } from "./bannerPicks";
import { adultName } from "../../lib/adult";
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

  it("keeps the mod of the day when there are more slides than fit", () => {
    const trending = [slide(3), slide(4), slide(5)];
    expect(mergeSlides([trending, [slide(1, true)]], 3).map((s) => s.card.id)).toEqual([3, 4, 1]);
    expect(mergeSlides([trending, null], 2).map((s) => s.card.id)).toEqual([3, 4]);
  });
});
