// Tests for the banner's picks: the list file, the pick of the day and how the sources' slides merge.
import { describe, expect, it } from "vitest";
import { mergeSlides, pickOfDay, readPicks, type BannerSlide } from "./bannerPicks";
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
});

const card = (id: number): GbCard => ({
  id, name: `mod ${id}`, url: "", image: null, submitter: null, category: null, character: null,
  likes: 0, views: 0, downloads: null, added: 0, updated: 0, nsfw: false, version: null,
});
const slide = (id: number, daily = false): BannerSlide => ({ card: card(id), tag: "", icon: "gift", why: "", daily });

describe("mergeSlides", () => {
  it("puts the first source's mod of the day first and shows each mod once", () => {
    const hand = [slide(1, true)];
    const top = [slide(2, true), slide(3), slide(1), slide(4)];
    expect(mergeSlides([hand, top]).map((s) => s.card.id)).toEqual([1, 3, 4]);
    // no hand pick yet: GameBanana's pick is the mod of the day
    expect(mergeSlides([null, top]).map((s) => [s.card.id, !!s.daily])).toEqual([[2, true], [3, false], [1, false], [4, false]]);
    expect(mergeSlides([null, top], 2)).toHaveLength(2);
  });
});
