// Changing profiles from the menu over the game, against the demo backend: the app's own functions, with what the running
// game shows sent at once, and which mods come out of a profile for one that goes in.
import { beforeAll, expect, it, vi } from "vitest";
import type { LiveGroup, ModEntry } from "../../lib/api";

const kept = new Map<string, string>();
vi.stubGlobal("localStorage", { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => { kept.set(k, v); }, removeItem: (k: string) => { kept.delete(k); } });
// nothing here asks GameBanana
const fetch = async () => { throw new Error("no network in tests"); };
vi.stubGlobal("fetch", fetch);
vi.stubGlobal("window", Object.assign(new EventTarget(), { location: { hash: "#overlay", search: "", pathname: "/" }, setTimeout, clearTimeout, fetch, matchMedia: () => ({ matches: false, addEventListener: () => {} }) }));
vi.mock("../../ui/toast", async (real) => ({ ...await real<object>(), toast: () => 1, retoast: () => true, dismissToast: () => {} }));
vi.mock("../../lib/demo/db", async (real) => ({ ...await real<object>(), demoWait: async () => {}, demoCount: async () => {} }));

const GAME = "zzz";
const { installDemo } = await import("../../lib/demo");
const { library, profiles, settings, skinMenu } = await import("../../lib/api");
const { undo } = await import("../../lib/history");
const { currentRoute } = await import("../../lib/store");
const { deleteProfile, quickNewProfile, setMembers, takeEditRequest } = await import("../profiles/actions");
const { outFor } = await import("./OverlayProfileMods");

const list = () => profiles.list(GAME);
const inUse = async () => (await list()).find((p) => p.active)!;

beforeAll(() => installDemo());

it("a new one opens in the menu, not on a page of the app", async () => {
  const before = await inUse(), route = currentRoute();
  const p = await quickNewProfile(GAME, "empty");
  expect(p && await profiles.members(p.id)).toEqual([]);
  expect((await inUse()).id).toBe(before.id);
  expect(takeEditRequest()).toEqual({ id: p!.id, focus: "rename" });
  expect(currentRoute()).toBe(route);
  await undo();
  expect((await list()).some((x) => x.id === p!.id)).toBe(false);
});

it("the running game gets the next profile when the one in use is deleted, and the old one back with Undo", async () => {
  const sent = vi.spyOn(skinMenu, "profile");
  const was = await inUse();
  await deleteProfile(GAME, was, await list());
  expect(sent.mock.calls.map(([, id]) => id)).toEqual([(await inUse()).id]);
  await undo();
  expect((await inUse()).name).toBe(was.name);
  expect(sent).toHaveBeenLastCalledWith(GAME, (await inUse()).id);
  sent.mockRestore();
});

it("a profile that isn't in use changes without a mod going on or off", async () => {
  const p = (await list()).find((x) => !x.active)!, on = async () => (await library.list(GAME)).filter((m) => m.enabled).map((m) => m.id);
  const before = await on(), ids = await profiles.members(p.id), m = (await library.list(GAME)).find((x) => !ids.includes(x.id))!;
  await setMembers(GAME, p.id, [m], []);
  expect(await profiles.members(p.id)).toContain(m.id);
  await setMembers(GAME, p.id, [], [m]);
  expect((await profiles.members(p.id)).sort()).toEqual(ids.sort());
  expect(await on()).toEqual(before);
});

it("one goes in, and what can't show beside it comes out", async () => {
  const mod = (id: string, parent?: string) => ({ id, name: id, game: GAME, character: "Ellen Joe", enabled: false, parent, tags: [] }) as unknown as ModEntry;
  const [a, b, hair, dress, part] = [mod("a"), mod("b"), mod("hair"), mod("dress"), mod("part", "dress")];
  const all = [a, b, hair, dress, part], inIt = new Set(["b", "hair", "dress"]);
  const group = { group: 1, character: "Ellen Joe", active: 0, mods: [{ modId: "a", slot: 1 }, { modId: "b", slot: 2 }] } as unknown as LiveGroup;
  const w = { name: "Ellen Joe", group, mods: [hair, dress, part], showing: null, here: false };
  // the dress changes the same parts as the skins do, the hair doesn't
  vi.spyOn(library, "overlapping").mockImplementation(async (_g, _ids, others) => others.filter((o) => o !== "hair"));
  const out = async (m: ModEntry, keep = false, has = inIt) => (await outFor(GAME, m, w, all, has, keep)).map((o) => o.id);
  expect(await out(a)).toEqual(["b", "dress"]);
  // two skins of one switch never show together, whatever is held down or set
  expect(await out(a, true)).toEqual(["b"]);
  expect(await out(part)).toEqual([]);
  expect(await out(dress, false, new Set(["b", "hair"]))).toEqual(["b"]);
  expect(await out(dress, true, new Set(["b", "hair"]))).toEqual([]);
  await settings.set(`${GAME}.oneSkin`, "0");
  expect(await out(dress)).toEqual([]);
});
