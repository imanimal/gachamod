// What Not interested teaches For you: fewer mods like the hidden ones, more so with each, never none of a character or
// creator the player has mods of, and all of it taken back when a mod is shown again.
import { describe, expect, it } from "vitest";
import type { GbCard, GbKind } from "./gamebanana";
import type { HiddenTraits } from "./prefs";
import { dislikesOf, rankPicks, traitsOf, type PickPool, type Taste } from "./recommend";

const NOW = 1_800_000_000;
let seq = 0;
const card = (character: string | null, creator: number, likes = 300, kind: GbKind = "outfit"): GbCard => ({
  id: ++seq, name: `${character} ${seq}`, url: "", image: null, submitter: { id: creator, name: `maker${creator}`, avatar: null } as GbCard["submitter"],
  category: null, character, likes, views: 0, downloads: null, added: NOW - 20 * 86400, updated: NOW, nsfw: false, version: null, kind,
});
const taste = (chars: Record<string, number>, makers: string[] = []): Taste =>
  ({ chars: new Map(Object.entries(chars)), makers: new Set(makers), have: new Set(), gone: new Set(), mods: [] });
const pool = (cards: GbCard[], me: Taste, liked: number[] = []): PickPool => ({ gbGameId: 1, cards, me, liked, bar: { bar: 300, median: 120 } });
const many = (n: number, make: (i: number) => GbCard) => Array.from({ length: n }, (_, i) => make(i));
/** Hide `cards`, as the app does: they leave the pool and what they were counts. */
function hide(p: PickPool, cards: GbCard[], limit = 20): GbCard[] {
  const traits: Record<string, HiddenTraits> = Object.fromEntries(cards.map((c) => [String(c.id), traitsOf(c, 1)]));
  const ids = cards.map((c) => c.id);
  return rankPicks({ ...p, cards: p.cards.filter((c) => !ids.includes(c.id)) }, dislikesOf(ids, traits, 1), { limit, now: NOW });
}
const count = (list: GbCard[], f: (c: GbCard) => boolean) => list.filter(f).length;

describe("For you after Not interested", () => {
  it("shows a hidden mod's character less with each one hidden", () => {
    const seen = many(30, (i) => card("Seed", 100 + i)), other = many(30, (i) => card("Yanagi", 200 + i));
    const p = pool([...seen, ...other], taste({}));
    const left = [0, 1, 2, 4].map((n) => count(hide(p, seen.slice(0, n)), (c) => c.character === "Seed"));
    expect(left[1]).toBeLessThan(left[0]!);
    expect(left[2]).toBeLessThan(left[1]!);
    expect(left[3]).toBeLessThanOrEqual(left[2]!);
  });

  it("shows a hidden mod's creator and type less too", () => {
    const by = many(20, (i) => card(`A${i}`, 7)), rest = many(20, (i) => card(`B${i}`, 300 + i));
    const p = pool([...by, ...rest], taste({}));
    expect(count(hide(p, by.slice(0, 3)), (c) => c.submitter!.id === 7)).toBeLessThan(count(hide(p, []), (c) => c.submitter!.id === 7));
    const ui = many(20, (i) => card(`C${i}`, 400 + i, 660, "ui")), outfits = many(20, (i) => card(`D${i}`, 500 + i, 300));
    const q = pool([...ui, ...outfits], taste({}));
    expect(count(hide(q, ui.slice(0, 6)), (c) => c.kind === "ui")).toBeLessThan(count(hide(q, []), (c) => c.kind === "ui"));
  });

  it("never drops a character or creator the player has mods of", () => {
    const mine = many(14, (i) => card("Yuzuha", 600 + i, 420)), others = many(60, (i) => card(`E${i % 12}`, 700 + i, 900));
    const p = pool([...mine, ...others], taste({ yuzuha: 1 }));
    expect(count(hide(p, []), (c) => c.character === "Yuzuha")).toBeGreaterThan(0);
    expect(count(hide(p, mine.slice(0, 12)), (c) => c.character === "Yuzuha")).toBeGreaterThan(0);
    const theirs = many(10, (i) => card(`F${i}`, 9, 700)), rest = many(60, (i) => card(`G${i % 12}`, 800 + i, 900));
    const q = pool([...theirs, ...rest], taste({}, ["maker9"]));
    expect(count(hide(q, []), (c) => c.submitter!.id === 9)).toBeGreaterThan(0);
    const after = hide(q, theirs.slice(0, 9));
    expect(count(after, (c) => c.submitter!.id === 9)).toBeGreaterThan(0);
    expect(after).toHaveLength(20);
    expect(new Set(after.map((c) => c.id)).size).toBe(20);
  });

  it("goes back to the picks from before when the mod is shown again", () => {
    const p = pool(many(40, (i) => card(`H${i % 5}`, 900 + (i % 9), 200 + i * 7)), taste({ h1: 3 }));
    const before = hide(p, []).map((c) => c.id);
    expect(hide(p, p.cards.slice(0, 3)).map((c) => c.id)).not.toEqual(before);
    expect(hide(p, []).map((c) => c.id)).toEqual(before);
  });

  it("leaves the picks on screen where they are", () => {
    const p = pool(many(40, (i) => card(`J${i % 5}`, 1000 + i, 200 + i * 7)), taste({}));
    const first = rankPicks(p, dislikesOf([], {}, 1), { limit: 20, now: NOW });
    const gone = first[2]!, kept = first.slice(0, 8).filter((c) => c !== gone);
    const next = rankPicks({ ...p, cards: p.cards.filter((c) => c !== gone) }, dislikesOf([gone.id], { [gone.id]: traitsOf(gone, 1) }, 1), { limit: 20, first: kept, now: NOW });
    expect(next.slice(0, 7)).toEqual(kept);
    expect(next).toHaveLength(20);
  });

  it("counts only the game's own hidden mods, and only ones it knows", () => {
    const a = card("Seed", 1), b = card("Seed", 2);
    const traits = { [a.id]: traitsOf(a, 1), [b.id]: traitsOf(b, 2) };
    expect(dislikesOf([a.id, b.id, 999_999], traits, 1)).toMatchObject({ n: 1, chars: new Map([["seed", 1]]) });
  });
});
