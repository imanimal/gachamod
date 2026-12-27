// The number on Mods counts the cards under To fix, and is red while one of them has something that hasn't been looked at.
import { expect, it } from "vitest";
import type { ConflictCard, KeysCard, ModCard } from "../fixes/cards";
import { conflictKey, fixSeenKey, hasNew, problemSeenKey } from "./toolsBadge";

const group = (...ids: string[]) => ({ mods: ids.map((modId) => ({ modId })) }) as unknown as ConflictCard["group"];
const mod = (modId: string) => ({ type: "mod", modId }) as ModCard;
const conflict = (...ids: string[]) => ({ type: "conflict", group: group(...ids) }) as ConflictCard;

it("knows which cards have something new", () => {
  const keys = [problemSeenKey("a", "bad_ini"), fixSeenKey("b"), conflictKey(group("d", "c"))];
  expect([mod("a"), mod("b"), mod("c"), mod("x")].map((c) => hasNew(c, keys))).toEqual([true, true, false, false]);
  expect([conflict("c", "d"), conflict("c", "x")].map((c) => hasNew(c, keys))).toEqual([true, false]);
  expect(hasNew({ type: "keys", mods: [{ modId: "a" }] } as KeysCard, keys)).toBe(false);
});
