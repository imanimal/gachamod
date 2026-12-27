// Every action of the window that turns mods on or off, run against the demo backend and then undone, redone and undone
// again: each time every mod of the game is exactly as it was then, the ones the action never named too.
import { beforeAll, describe, expect, it, vi } from "vitest";
import type { ModEntry } from "../../lib/api";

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
const { library, live, profiles, settings } = await import("../../lib/api");
const { entries, redo, undo } = await import("../../lib/history");
const { changeStates, removeMods, toggleMods } = await import("./data");
const { keepBoth, setInProfile, setParent } = await import("./actions");
const { dropInProfile } = await import("./drops");
const { afterInstall } = await import("./afterInstall");
const { turnOff } = await import("../modtools/toolsBadge");
const { muteDeadEnds, unmute } = await import("../tools/deadEnds");
const { makeLive, pickLive, reloadLive, setAll, stopLive } = await import("../ingame/data");
const { switchProfile } = await import("../profiles/data");

const list = () => library.list(GAME);
const mod = async (name: string): Promise<ModEntry> => (await list()).find((m) => m.name === name)!;
/** Every mod, on or off, where it switches in game and which skin shows, and what each profile has on. */
async function picture() {
  const info = await live.info(GAME);
  const all = await profiles.list(GAME);
  const members = await Promise.all(all.filter((p) => !p.active).map(async (p) => `${p.name}: ${(await profiles.members(p.id)).sort().join(" ")}`));
  return [...(await list()).map((m) => `${m.name} on=${m.enabled} standby=${!!m.standby} parent=${m.parent ?? ""}`).sort(),
    ...info.groups.map((g) => `${g.group} ${g.character} shows ${g.active}: ${g.mods.map((m) => `${m.slot} ${m.modId}`).join(", ")}`), `every character: ${info.all}`, ...members];
}

/** Do it, then Undo, Redo and Undo from the undo list. */
async function thereAndBack(act: () => Promise<unknown>) {
  const before = await picture(), steps = entries().length;
  await act();
  const after = await picture();
  expect(after).not.toEqual(before);
  expect(entries().length).toBe(steps + 1);
  expect(await undo()).toBe(true);
  expect(await picture()).toEqual(before);
  expect(await redo()).toBe(true);
  expect(await picture()).toEqual(after);
  expect(await undo()).toBe(true);
  expect(await picture()).toEqual(before);
}

const ELLEN = ["Ellen Thicc & Simple", "The troubles of a shark", "Ellen - Back to Black"];

describe("Undo and Redo of everything that turns mods on or off", () => {
  beforeAll(async () => {
    installDemo();
    // two outfits of Ellen's on ("Keep both"), a third off, nothing switching in game
    await live.setAll(GAME, false);
    const ids = await Promise.all(ELLEN.map(async (n) => (await mod(n)).id));
    await library.setEnabled(GAME, ids.slice(0, 2), true, false);
    await library.setEnabled(GAME, ids.slice(2), false);
    expect((await Promise.all(ELLEN.map(mod))).map((m) => m.enabled)).toEqual([true, true, false]);
  });

  describe("plain mods", () => {
    it("a card's switch, the bulk bar and a download's row", async () => {
      await thereAndBack(async () => toggleMods(GAME, [(await mod(ELLEN[0]!)).id], false, await list()));
      await thereAndBack(async () => toggleMods(GAME, [(await mod(ELLEN[2]!)).id], true, await list()));
      await thereAndBack(async () => toggleMods(GAME, (await list()).filter((m) => m.enabled).map((m) => m.id), false, await list()));
      await thereAndBack(async () => keepBoth(GAME, await mod(ELLEN[2]!)));
    });

    it("Wear, Turn all off and Shuffle outfits", async () => {
      const [a, b, c] = await Promise.all(ELLEN.map(mod));
      await thereAndBack(async () => changeStates(GAME, "x", [c!.id], [a!.id], await list()));
      await thereAndBack(async () => changeStates(GAME, "x", [], [a!.id, b!.id], await list()));
    });

    it("the other mod of a conflict, and muting", async () => {
      const m = await mod(ELLEN[1]!);
      await thereAndBack(() => turnOff(GAME, [m.id], [m.name]));
      const row = { modId: m.id, name: m.name, enabled: true } as Parameters<typeof muteDeadEnds>[1][number];
      await thereAndBack(() => muteDeadEnds(GAME, [row]));
      await muteDeadEnds(GAME, [row]);
      await thereAndBack(() => unmute(GAME, row));
      await undo();
    });

    it("the profile in use, and a profile that got in use since", async () => {
      const p = (await profiles.list(GAME)).find((x) => x.active)!, m = await mod(ELLEN[0]!), off = await mod(ELLEN[2]!);
      await thereAndBack(() => setInProfile(GAME, p, [m], false));
      await thereAndBack(() => dropInProfile(GAME, p, [off.id]));
      const other = await profiles.create(GAME, "Other", p.id);
      await thereAndBack(() => switchProfile(GAME, other, p));
      // added while another profile was in use, undone once this one is: the two outfits it has on stay on
      await setInProfile(GAME, other, [off], true);
      await profiles.activate(other.id);
      const on = async () => (await Promise.all(ELLEN.map(mod))).map((x) => x.enabled);
      expect(await on()).toEqual([true, true, true]);
      await undo();
      expect(await on()).toEqual([true, true, false]);
      await redo();
      expect(await on()).toEqual([true, true, true]);
      await undo();
      await profiles.activate(p.id);
      await profiles.remove(other.id);
    });

    it("a profile's list and a switch, with a mod that is gone by then", async () => {
      const p = (await profiles.list(GAME)).find((x) => x.active)!, [a, b, c] = await Promise.all(ELLEN.map(mod));
      const other = await profiles.create(GAME, "Other", p.id), last = () => said.splice(0).filter((x) => x.includes("any more"));
      await setInProfile(GAME, other, [a!, b!], false);
      await switchProfile(GAME, other, p);
      await settings.set("trash.days", "14");
      await library.remove(GAME, [a!.id]);
      last();
      expect(await undo()).toBe(true);
      expect(last()).toEqual([`${a!.name} isn't in the Mods folder any more`]);
      // the rest of the list goes back
      expect(await profiles.members(other.id)).not.toContain(b!.id);
      expect(await undo()).toBe(true);
      expect(last()).toEqual([`${a!.name} isn't in the Mods folder any more`]);
      expect(await profiles.members(other.id)).toContain(b!.id);
      // with none of them left the step is still done, so the ones before it can be undone
      await setInProfile(GAME, other, [c!], true);
      await library.remove(GAME, [c!.id]);
      expect(await undo()).toBe(true);
      expect(last()).toEqual([`${c!.name} isn't in the Mods folder any more`]);
      for (const gone of await library.trash(GAME)) await library.trashRestore(gone.id);
      await library.setEnabled(GAME, [a!.id], true, false);
      await profiles.remove(other.id);
    });

    it("a new mod that turned on by itself", async () => {
      const m = await mod(ELLEN[2]!);
      await thereAndBack(() => afterInstall("Installed Ellen - Back to Black for Ellen Joe", GAME, [m.id]));
    });

    it("a mod from a .gmod file stays off", async () => {
      const m = await mod(ELLEN[2]!), before = await picture();
      expect(m.enabled).toBe(false);
      await afterInstall("Installed Ellen - Back to Black for Ellen Joe", GAME, [m.id], true);
      expect(await picture()).toEqual(before);
    });

    it("a mod that is gone by then is left out, and the step still works", async () => {
      const [a, b] = await Promise.all(ELLEN.map(mod));
      await settings.set("trash.days", "14");
      await toggleMods(GAME, [a!.id, b!.id], false, await list());
      // removed elsewhere, so the undo list doesn't know
      await library.remove(GAME, [a!.id]);
      said.length = 0;
      expect(await undo()).toBe(true);
      expect(said.filter((x) => x.includes("any more"))).toEqual([`${a!.name} isn't in the Mods folder any more`]);
      expect((await mod(ELLEN[1]!)).enabled).toBe(true);
      await library.trashRestore((await library.trash(GAME))[0]!.id);
      await library.setEnabled(GAME, [a!.id], true, false);
      // with every mod of it gone it leaves the list, and the step before it can be undone
      await toggleMods(GAME, [b!.id], false, await list());
      await toggleMods(GAME, [a!.id], false, await list());
      const last = entries()[0]!;
      await library.remove(GAME, [a!.id]);
      expect(await undo()).toBe(false);
      expect(last.state).toBe("gone");
      await library.trashRestore((await library.trash(GAME))[0]!.id);
      expect(await undo()).toBe(true);
      await library.setEnabled(GAME, [a!.id], true, false);
    });
  });

  describe("skins that switch in game", () => {
    const ellens = async () => (await live.info(GAME)).groups.find((g) => g.character === "Ellen Joe")!;

    it("start and stop switching", async () => {
      const ids = (await list()).filter((m) => m.character === "Ellen Joe" && m.iniCount > 0).map((m) => m.id);
      await thereAndBack(() => makeLive(GAME, ids, "Ellen Joe"));
      await thereAndBack(() => setAll(GAME, true));
      await makeLive(GAME, ids, "Ellen Joe");
      await thereAndBack(() => setAll(GAME, true));
      await thereAndBack(async () => stopLive(GAME, [(await ellens()).mods[1]!.modId], "Ellen Joe"));
      await thereAndBack(() => stopLive(GAME, ids, "Ellen Joe"));
      await setAll(GAME, true);
      await thereAndBack(() => setAll(GAME, false));
    });

    it("pick another, keep both, remove the one showing, become a sub-mod", async () => {
      await reloadLive(GAME);
      const g = await ellens();
      const shown = g.mods.find((m) => m.slot === g.active)!, other = g.mods.find((m) => m.slot !== g.active)!;
      await thereAndBack(() => pickLive(GAME, g, other.slot));
      await thereAndBack(async () => toggleMods(GAME, [other.modId], true, await list()));
      await thereAndBack(async () => toggleMods(GAME, [shown.modId], false, await list()));
      await thereAndBack(async () => keepBoth(GAME, await mod(other.name)));
      await thereAndBack(async () => removeMods(GAME, [await mod(shown.name)]));
      await thereAndBack(async () => setParent(GAME, await mod(other.name), (await mod("Soul Vessel Miyabi")).id));
      // the skin picked before is gone by then: the step leaves the list, the one before it still works
      await toggleMods(GAME, [(await mod("Soul Vessel Miyabi")).id], false, await list());
      await pickLive(GAME, g, other.slot);
      const pick = entries()[0]!;
      await library.remove(GAME, [shown.modId]);
      expect(await undo()).toBe(false);
      expect(pick.state).toBe("gone");
      expect(await undo()).toBe(true);
      expect((await mod("Soul Vessel Miyabi")).enabled).toBe(true);
      await library.trashRestore((await library.trash(GAME))[0]!.id);
    });
  });

  it("a removed mod is back at once for ten minutes, and later downloads again: as it was, not as a new mod", async () => {
    await live.setAll(GAME, false);
    await settings.set("trash.days", "0");
    const { demoDb } = await import("../../lib/demo/db");
    const again = vi.spyOn(await import("../../lib/gamebanana"), "queueLatest").mockResolvedValue({ id: 1 } as never);
    const now = Date.now;
    let ahead = 0;
    vi.spyOn(Date, "now").mockImplementation(() => now() + ahead);
    const ids = await Promise.all(ELLEN.map(async (n) => (await mod(n)).id));
    await library.setEnabled(GAME, ids.slice(0, 2), true, false);
    await library.setEnabled(GAME, ids.slice(2), false);
    // one that was on next to another outfit, and one that was off
    for (const name of [ELLEN[0]!, ELLEN[2]!]) {
      const m = await mod(name), before = await picture();
      await thereAndBack(() => removeMods(GAME, [m]));
      expect(again).not.toHaveBeenCalled();
      await removeMods(GAME, [m]);
      ahead += 601_000;
      await undo();
      expect(again).toHaveBeenCalledTimes(1);
      again.mockClear();
      expect(await mod(name)).toBeUndefined();
      // the installer puts a mod back turned off, under its old id
      demoDb.mods.get(GAME)!.unshift({ ...m, enabled: false });
      await afterInstall(`Installed ${name} for Ellen Joe`, GAME, [m.id]);
      expect(await picture()).toEqual(before);
    }
    // the player stops that download and installs the mod again later: a new one, so it turns on
    const m = await mod(ELLEN[2]!), { queue } = await import("../../lib/api");
    await removeMods(GAME, [m]);
    ahead += 601_000;
    await undo();
    vi.spyOn(queue, "get").mockResolvedValue({ items: [{ id: 1, state: "cancelled" }] } as never);
    demoDb.mods.get(GAME)!.unshift({ ...m, enabled: false });
    await afterInstall("Installed Ellen - Back to Black for Ellen Joe", GAME, [m.id]);
    expect((await mod(ELLEN[2]!)).enabled).toBe(true);
  });
});

describe("a file put in the place of another one", () => {
  it("changes places with it on Undo and Redo, on or off and with what the player set since", async () => {
    const { demoDb } = await import("../../lib/demo/db"), { demoReplaced } = await import("../../lib/demo/library"), { sayNowUsing } = await import("./afterInstall");
    // an update is undone the same way: the version from before is back, and the mod stays on
    for (const [how, label] of [["swap", "Switched to weapon.zip"], ["update", "Updated The troubles"]] as const) {
    const old = await mod(ELLEN[1]!), file = async () => (await mod(ELLEN[1]!)).source!.fileName;
    const put = (m: ModEntry) => demoDb.mods.set(GAME, demoDb.mods.get(GAME)!.map((x) => (x.id === m.id ? m : x)));
    put({ ...old, source: { ...old.source!, fileName: "outfit.zip" } });
    const was = await mod(ELLEN[1]!);
    put({ ...was, source: { ...was.source!, fileName: "weapon.zip" } });
    await sayNowUsing("Now using weapon.zip", { game: GAME, modId: old.id }, { trash: demoReplaced(was), file: "weapon.zip", how });
    expect(entries()[0]!.label.startsWith(label), entries()[0]!.label).toBe(true);
    expect(await undo()).toBe(true);
    expect([await file(), (await mod(ELLEN[1]!)).enabled]).toEqual(["outfit.zip", was.enabled]);
    expect(await redo()).toBe(true);
    expect(await file()).toBe("weapon.zip");
    expect(await undo()).toBe(true);
    expect(await file()).toBe("outfit.zip");
    }
  });
});
