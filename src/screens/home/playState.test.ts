import { expect, test } from "vitest";
import { ICON, SETTLE_MS, doingOf, pressCounts, sinceWhen, wordOf, type Doing, type Facts } from "./playState";

const facts = (f: Partial<Facts>): Facts => ({ running: false, hung: false, launching: false, stopping: false, stays: false, ...f });

test("the button names what a press does in every state", () => {
  const says = (f: Partial<Facts>) => wordOf(doingOf(facts(f)));
  expect(says({})).toBe("Play");
  expect(says({ launching: true })).toBe("Cancel");
  expect(says({ running: true })).toBe("Stop");
  // the game came up before the start was cleared
  expect(says({ running: true, launching: true })).toBe("Stop");
  expect(says({ running: true, hung: true })).toBe("End task");
  expect(says({ running: true, stays: true })).toBe("End task");
  for (const f of [{ running: true }, { running: true, hung: true }, { launching: true }]) expect(says({ ...f, stopping: true })).toBe("Stopping");
  // a note of a game that is gone doesn't linger on Play
  expect(says({ hung: true, stays: true })).toBe("Play");
});

test("only Play has the play icon", () => {
  expect(Object.entries(ICON).filter(([, i]) => i === "play").map(([d]) => d)).toEqual(["play"]);
});

test("a second press right after the button changed doesn't count", () => {
  let s = sinceWhen(null, "zzz", "play", 1000);
  const to = (d: Doing, at: number) => { s = sinceWhen(s, "zzz", d, at); };
  // the first press on a page that just opened does
  expect(pressCounts(s, 1000)).toBe(true);
  to("launching", 2000);
  expect(pressCounts(s, 2150)).toBe(false);
  // it says the same for a while: the wait doesn't start over
  to("launching", 2600);
  expect(pressCounts(s, 2000 + SETTLE_MS)).toBe(true);
  // the game closed as Stop was pressed: that press doesn't start it again
  to("running", 9000);
  to("play", 20_000);
  expect(pressCounts(s, 20_100)).toBe(false);
  expect(pressCounts(s, 20_000 + SETTLE_MS)).toBe(true);
});

test("switching to another game isn't a change of the button", () => {
  const zzz = sinceWhen(null, "zzz", "running", 1000);
  expect(pressCounts(sinceWhen(zzz, "gi", "play", 1100), 1101)).toBe(true);
});
