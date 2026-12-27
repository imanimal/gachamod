// Clicks on profiles while a switch runs: the last one counts, the ring goes to it at once, and Undo goes back to the
// profile from before the first.
import { beforeAll, beforeEach, expect, it, vi } from "vitest";

const kept = new Map<string, string>();
vi.stubGlobal("localStorage", { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => { kept.set(k, v); }, removeItem: (k: string) => { kept.delete(k); } });
// nothing here asks GameBanana
const fetch = async () => { throw new Error("no network in tests"); };
vi.stubGlobal("fetch", fetch);
vi.stubGlobal("window", Object.assign(new EventTarget(), { location: { hash: "", search: "", pathname: "/" }, setTimeout, clearTimeout, fetch, matchMedia: () => ({ matches: false, addEventListener: () => {} }) }));
const said = vi.hoisted(() => [] as string[]);
vi.mock("../../ui/toast", async (real) => ({ ...await real<object>(), toast: (text: string) => said.push(text), retoast: () => true, dismissToast: () => {} }));
vi.mock("../../lib/demo/db", async (real) => ({ ...await real<object>(), demoWait: async () => {}, demoCount: async () => {} }));

const GAME = "zzz";
const { installDemo } = await import("../../lib/demo");
const { profiles } = await import("../../lib/api");
const { entries, undo } = await import("../../lib/history");
const { currentRoute, go } = await import("../../lib/store");
const { pickProfile } = await import("./actions");
const { switchingNow } = await import("./data");

const list = () => profiles.list(GAME);
const inUse = async () => (await list()).find((p) => p.active)!.name;
const idle = () => vi.waitFor(() => { if (switchingNow(GAME)) throw new Error("still switching"); });
const real = profiles.activate;
/** The switches sent, and a gate each one waits at. */
let sent: number[] = [];
let gates: Array<() => void> = [];

beforeAll(async () => {
  installDemo();
  await profiles.create(GAME, "Third", null);
});
beforeEach(() => {
  sent = []; gates = [];
  vi.spyOn(profiles, "activate").mockImplementation(async (id) => { sent.push(id); await new Promise<void>((open) => { gates.push(open); }); return real(id); });
});
const asked = () => vi.waitFor(() => { if (!gates.length) throw new Error("nothing sent"); });
const through = async () => { await asked(); gates.shift()!(); };

it("goes on to the last one clicked, and skips the ones between", async () => {
  const all = await list(), [a, b, c] = all as [typeof all[0], typeof all[0], typeof all[0]], steps = entries().length;
  expect(a.active).toBe(true);
  pickProfile(GAME, b, all);
  expect(switchingNow(GAME)?.id).toBe(b.id);
  await asked();
  pickProfile(GAME, a, all);
  pickProfile(GAME, c, all);
  expect(switchingNow(GAME)?.id).toBe(c.id);
  await through();
  await through();
  await idle();
  expect(sent).toEqual([b.id, c.id]);
  expect(await inUse()).toBe(c.name);
  // one step back, to where it was before the first click
  expect(entries().length).toBe(steps + 1);
  const back = undo();
  await through();
  await back;
  expect(await inUse()).toBe(a.name);
});

it("switches back to the one still in use instead of opening its page", async () => {
  const all = await list(), a = all.find((p) => p.active)!, b = all.find((p) => !p.active)!, steps = entries().length;
  go("home");
  pickProfile(GAME, b, all);
  await asked();
  pickProfile(GAME, a, all);
  await through();
  await through();
  await idle();
  expect(sent).toEqual([b.id, a.id]);
  expect(await inUse()).toBe(a.name);
  expect(currentRoute().view).toBe("home");
  expect(entries().length).toBe(steps);
  // nothing runs any more: a click on it opens its page (which remembers where the last one was scrolled to)
  vi.stubGlobal("document", { querySelector: () => null });
  pickProfile(GAME, a, await list());
  Reflect.deleteProperty(globalThis, "document");
  expect(currentRoute()).toMatchObject({ view: "profiles", profile: a.id });
});

it("goes on after one that failed, and tells of a failure only when it was the last", async () => {
  const all = await list(), [b, c] = all.filter((p) => !p.active) as [typeof all[0], typeof all[0]];
  said.length = 0;
  vi.mocked(profiles.activate).mockImplementationOnce(async (id) => { sent.push(id); await new Promise<void>((open) => { gates.push(open); }); throw new Error("held open"); });
  pickProfile(GAME, b, all);
  await asked();
  pickProfile(GAME, c, all);
  await through();
  await through();
  await idle();
  expect(await inUse()).toBe(c.name);
  expect(said.filter((s) => s.includes("held open"))).toEqual([]);
  vi.mocked(profiles.activate).mockImplementationOnce(async () => { throw new Error("held open"); });
  pickProfile(GAME, b, await list());
  await idle();
  await vi.waitFor(() => { expect(said.some((s) => s.includes("held open"))).toBe(true); });
  expect(await inUse()).toBe(c.name);
});

it("sends nothing for clicks that end where they began before the first one went out", async () => {
  const all = await list(), a = all.find((p) => p.active)!, b = all.find((p) => !p.active)!;
  pickProfile(GAME, b, all);
  pickProfile(GAME, a, all);
  await idle();
  expect(sent).toEqual([]);
  expect(await inUse()).toBe(a.name);
});
