// The offer to take back what an earlier gachamod fix got wrong: once for each mod, for all of them at a time.
import { beforeEach, describe, expect, it, vi } from "vitest";

const fake = vi.hoisted(() => ({
  toasts: [] as Array<{ text: string; run: () => Promise<void>; more: string; end: () => void }>,
  fixed: [] as string[][],
  prefs: {} as Record<string, unknown>,
  held: {} as Record<string, object>,
  warn: true,
}));
vi.mock("../../lib/api", () => ({}));
vi.mock("../../lib/fixes", () => ({
  viewFixes: () => ({ label: "View problems", run: () => {} }), onHealth: () => {}, fixWarningsPref: { ready: Promise.resolve(), get: () => fake.warn },
  fixMods: async (_: string, ids: string[], byHand: boolean) => { fake.fixed.push(ids); return byHand ? 0 : ids.length; },
}));
vi.mock("../../lib/holds", () => ({ holdsPref: { ready: Promise.resolve() }, holdsNow: () => fake.held }));
vi.mock("../../lib/prefs", () => ({ jsonPref: (k: string, d: unknown) => ({ ready: Promise.resolve(), get: () => fake.prefs[k] ?? d, set: async (v: unknown) => { fake.prefs[k] = v; } }) }));
vi.mock("../../ui/toast", () => ({
  dismissToast: () => fake.toasts.at(-1)!.end(),
  toast: (text: string, _tone: unknown, a: { run: () => Promise<void> }, more: { label: string }, o: { onEnd: () => void }) => { let done = false; return fake.toasts.push({ text, run: a.run, more: more.label, end: () => { if (!done) { done = true; o.onEnd(); } } }); },
}));

import type { ModHealthRow } from "../../lib/api";
import { offerTakeBack } from "./wrongFixes";

const rows = (...wrong: Array<[string, number]>) => wrong.map(([modId, n]) => ({ modId, name: modId, enabled: true, status: "broken", reasons: [], since: null, tool: null, swaps: 0, wrong: n, needsAuthor: false, tried: null, reviewed: true }) as ModHealthRow);

describe("taking back a wrong fix", () => {
  beforeEach(() => { fake.toasts.at(-1)?.end(); Object.assign(fake, { toasts: [], fixed: [], prefs: {}, held: {}, warn: true }); });

  it("offers it once, for all of them", async () => {
    await offerTakeBack("zzz", rows(["ben", 2], ["grace", 1], ["belle", 0]));
    await offerTakeBack("zzz", rows(["ben", 2], ["grace", 1], ["belle", 0]));
    expect(fake.toasts.map((x) => [x.text, x.more])).toEqual([["An earlier gachamod fix went wrong in ben and grace. Take that fix back?", "View problems"]]);
    await fake.toasts[0]!.run();
    expect(fake.fixed).toEqual([["ben", "grace"]]);
    await offerTakeBack("zzz", rows(["ben", 2], ["grace", 1]));
    expect(fake.toasts).toHaveLength(1);
  });

  it("asks again only when another mod has one", async () => {
    await offerTakeBack("zzz", rows(["ben", 2]));
    fake.toasts[0]!.end(); // timed out
    await offerTakeBack("zzz", rows(["ben", 2]));
    expect(fake.toasts).toHaveLength(1);
    await offerTakeBack("zzz", rows(["ben", 2], ["lucy", 6]));
    expect(fake.toasts[1]!.text).toBe("An earlier gachamod fix went wrong in ben and lucy. Take that fix back?");
  });

  it("says nothing without one, for mods whose problems are set aside, or with the warnings muted", async () => {
    await offerTakeBack("zzz", rows(["belle", 0]));
    fake.held = { ben: {} };
    await offerTakeBack("zzz", rows(["ben", 2]));
    fake.held = {};
    fake.warn = false;
    await offerTakeBack("zzz", rows(["ben", 2]));
    expect(fake.toasts).toEqual([]);
  });
});
