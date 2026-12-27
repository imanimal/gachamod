// Hiding and deleting profiles against the demo backend, with Undo and Redo of each, and restoring from Recently deleted.
import { beforeAll, expect, it, vi } from "vitest";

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
const { redo, undo } = await import("../../lib/history");
const { deleteProfile, restoreDeleted, setHidden } = await import("./actions");

const list = () => profiles.list(GAME);
const names = async () => (await list()).map((p) => `${p.name}${p.active ? "*" : ""}${p.hidden ? "-" : ""}`);
/** Deleted in this test: the demo starts with one too. */
const gone = async () => (await profiles.deleted(GAME)).map((d) => d.profile.name).filter((n) => n !== "Old loadout");
const find = async (name: string) => (await list()).find((p) => p.name === name)!;

beforeAll(async () => {
  installDemo();
  await profiles.create(GAME, "Third", null);
});

it("hides and shows profiles, and never the one in use", async () => {
  expect(await names()).toEqual(["Default*", "Victoria Housekeeping", "Third"]);
  await setHidden(GAME, await list(), true);
  const both = ["Default*", "Victoria Housekeeping-", "Third-"];
  expect(await names()).toEqual(both);
  expect(await undo()).toBe(true);
  expect(await names()).toEqual(["Default*", "Victoria Housekeeping", "Third"]);
  expect(await redo()).toBe(true);
  expect(await names()).toEqual(both);
  await setHidden(GAME, [await find("Third")], false);
  expect(await names()).toEqual(["Default*", "Victoria Housekeeping-", "Third"]);
});

it("restores a deleted profile whole, and Undo and Redo never make a second one", async () => {
  const mods = await profiles.members((await find("Victoria Housekeeping")).id);
  await deleteProfile(GAME, await find("Victoria Housekeeping"), await list());
  expect([await names(), await gone()]).toEqual([["Default*", "Third"], ["Victoria Housekeeping"]]);
  await restoreDeleted(GAME, (await profiles.deleted(GAME))[0]!);
  const back = ["Default*", "Victoria Housekeeping-", "Third"];
  expect([await names(), await gone()]).toEqual([back, []]);
  expect(await profiles.members((await find("Victoria Housekeeping")).id)).toEqual(mods);
  // Undo of the restore, then of the delete
  await undo();
  expect([await names(), await gone()]).toEqual([["Default*", "Third"], ["Victoria Housekeeping"]]);
  await undo();
  expect([await names(), await gone()]).toEqual([back, []]);
  await redo();
  await redo();
  expect([await names(), await gone()]).toEqual([back, []]);
});

it("deleting the one in use goes to one that shows", async () => {
  await deleteProfile(GAME, await find("Default"), await list());
  expect([await names(), await gone()]).toEqual([["Victoria Housekeeping-", "Third*"], ["Default"]]);
  await undo();
  expect([await names(), await gone()]).toEqual([["Default*", "Victoria Housekeeping-", "Third"], []]);
});
