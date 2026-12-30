// What the message after an install says and offers: a game's first mod, several of one character in a run, and a mod that still lacks
// another one.
import { beforeEach, describe, expect, it, vi } from "vitest";

interface Said { id: number; text: string; bad: unknown; buttons: string[]; run: Array<() => unknown>; link?: string }
const fake = vi.hoisted(() => ({
  mods: [] as Array<{ id: string; name: string; enabled: boolean; character: string | null; source?: { modId: number; fileId: number; fileName?: string } }>,
  rows: [] as Array<Record<string, unknown>>,
  left: 0,
  game: {} as Record<string, unknown>,
  played: 0,
  got: [] as number[],
  went: [] as unknown[],
  /** Mods with a card in Problems. */
  cards: [] as string[],
  said: [] as Said[],
  picked: null as number | null,
  /** What a running game needs before it shows them, as lib/reload.ts says it. */
  needs: null as string | null,
  route: { view: "browse" } as { view: string; modId?: number },
}));

vi.mock("../../lib/i18n", () => {
  const fill = (s: string, p?: Record<string, unknown>) => s.replace(/\{(\w+)\}/g, (m, k: string) => (p && k in p ? String(p[k]) : m));
  return { t: fill, tn: (n: number, one: string, more: string, p?: object) => fill(n === 1 ? one : more, { ...p, n }), tb: (s: string) => s, stops: (l: string[], end = false) => l.join(". ") + (end ? "." : "") };
});
vi.mock("../../lib/api", () => ({
  errorText: String,
  library: {
    list: async () => fake.mods.map((m) => ({ ...m })),
    // the character's other skins go off, as the core does it
    setEnabled: async (_: string, ids: string[]) => {
      const who = fake.mods.find((m) => m.id === ids[0])!.character, changed = [];
      for (const m of fake.mods) {
        const on = ids.includes(m.id) || (m.enabled && (!who || m.character !== who));
        if (on !== m.enabled) { m.enabled = on; changed.push({ ...m }); }
      }
      return { changed, removed: [], notes: [] };
    },
  },
  queue: { get: async () => ({ items: fake.rows, summary: { running: 0, waiting: fake.left, needsChoice: 0, done: 0, failed: 0 } }) },
  settings: { get: async () => null },
}));
const button = (l?: { label: string; run: () => unknown }) => (l ? [l] : []);
vi.mock("../../ui/toast", () => ({
  toast: (text: string, bad: unknown, a?: { label: string; run: () => unknown }, b?: { label: string; run: () => unknown }, o?: { place?: { text: string } }) => {
    const l = [...button(a), ...button(b)];
    fake.said.push({ id: fake.said.length + 1, text, bad, buttons: l.map((x) => x.label), run: l.map((x) => x.run), link: o?.place?.text });
    return fake.said.length;
  },
  retoast: (id: number, text: string, a?: { label: string; run: () => unknown }) => { const s = fake.said[id - 1]!, l = button(a); s.text = text; s.buttons = l.map((x) => x.label); s.run = l.map((x) => x.run); s.link = undefined; return true; },
  dismissToast: () => {},
}));
vi.mock("../../lib/toastGo", () => ({ showDownloads: () => ({ label: "Show downloads", run: () => {} }), viewMod: () => ({ label: "View mod", run: () => {} }) }));
vi.mock("../../lib/history", () => ({ record: () => {} }));
vi.mock("../../lib/store", () => ({ currentGame: () => fake.game, currentRoute: () => fake.route, goIn: (_: string, r: unknown) => { fake.went.push(r); } }));
vi.mock("../../lib/gamebanana", () => ({ takePickedOf: () => fake.picked }));
vi.mock("../../lib/where", () => ({ place: (text: string) => ({ text }) }));
vi.mock("../browse/actions", () => ({ wantFiles: () => {}, installLatest: async (_: string, id: number) => { fake.got.push(id); } }));
vi.mock("../browse/state", () => ({ gbModOfRoute: (r: { modId?: number }) => r.modId ?? null, openGbMod: () => {} }));
vi.mock("../../lib/needs", () => ({ lackOf: (g: { lacks?: string }) => g.lacks ?? null }));
vi.mock("../home/PlayButton", () => ({ canPlay: () => true, doingNow: (g: { doing?: string }) => g.doing ?? "play", press: () => { fake.played++; } }));
vi.mock("../../lib/reload", () => ({ stillNeeds: async () => (fake.needs ? { say: (s: string) => `${s}. ${fake.needs}`, act: { label: "Load it now", run: () => {} } } : null) }));
vi.mock("../../lib/fixes", () => ({ fixMods: async () => {} }));
vi.mock("../fixes/left", () => ({ leftIn: (_: string, id: string) => (fake.cards.includes(id) ? 1 : 0) }));
vi.mock("../first/state", () => ({ firstPage: () => null }));
vi.mock("../downloads/nextStep", () => ({ nextStep: () => null }));
vi.mock("../ingame/data", () => ({ liveCharacterOf: () => null }));
vi.mock("../settings/automatic", () => ({ enableNewPref: { ready: Promise.resolve(), get: () => true } }));
vi.mock("./data", () => ({ flips: () => ({}), publish: () => {}, putStates: async () => {}, takeAwaited: async () => undefined }));

type After = typeof import("./afterInstall");
let after: After;
const last = (): Said => fake.said[fake.said.length - 1]!;
const mod = (id: string, character: string | null = null, page?: number) => {
  fake.mods.push({ id, name: id, enabled: false, character, source: page ? { modId: page, fileId: 1 } : undefined });
  return id;
};

beforeEach(async () => {
  Object.assign(fake, { mods: [], rows: [], left: 0, game: { id: "zzz" }, played: 0, got: [], went: [], cards: ["Coat"], said: [], picked: null, needs: null, route: { view: "browse" } });
  vi.resetModules();
  after = await import("./afterInstall");
});

describe("a game's first mod", () => {
  const install = (text = "Installed Coat for Ellen Joe", who: string | null = "Ellen Joe") => after.afterInstall(text, "zzz", [mod("Coat", who)]);

  it("says how to see it, with Play on the message", async () => {
    await install();
    expect(last().text).toBe("Installed Coat and turned it on. Press Play, then switch to Ellen Joe in the game to see it");
    expect(last().buttons).toEqual(["Play", "View mod"]);
    last().run[0]!();
    expect(fake.played).toBe(1);
  });

  it("names nobody for a mod without a character", async () => {
    await install("Installed Coat", null);
    expect(last().text).toBe("Installed Coat and turned it on. Press Play to see it");
  });

  it("keeps the plain words while Play can't start the game, or it runs", async () => {
    for (const now of [{ id: "zzz", lacks: "loader" }, { id: "zzz", doing: "running" }, { id: "gi" }]) {
      Object.assign(fake, { game: now, mods: [] });
      vi.resetModules();
      after = await import("./afterInstall");
      await install();
      expect(last().text).toBe("Installed the mod and turned it on");
      expect(last().buttons).toEqual(["View mod"]);
    }
  });

  it("is only the first", async () => {
    mod("Hat", "Jane Doe");
    await install();
    expect(last().text).toBe("Installed the mod and turned it on");
  });
});

describe("a mod whose page has several files", () => {
  it("says it is one of them, with the way to the others", async () => {
    fake.picked = 4;
    await after.afterInstall("Installed Coat", "zzz", [mod("Hat"), mod("Coat", null, 77)].slice(1));
    expect([last().text, last().link]).toEqual(["Installed the mod and turned it on.", "Other files"]);
  });
  it("doesn't on the page itself, which shows them", async () => {
    Object.assign(fake, { picked: 4, route: { view: "browse", modId: 77 } });
    await after.afterInstall("Installed Coat", "zzz", [mod("Hat"), mod("Coat", null, 77)].slice(1));
    expect([last().text, last().link]).toEqual(["Installed the mod and turned it on", undefined]);
  });
});

describe("a library other mods call", () => {
  const glow = () => { const id = mod("GlowFX"); Object.assign(fake.mods.at(-1)!, { library: "GlowFX", enabled: true }); return id; };
  it("that came along keeps its own message beside the mod's", async () => {
    await after.afterInstall("Installed Coat", "zzz", [mod("Hat"), mod("Coat")].slice(1));
    await after.afterInstall("Got GlowFX, which Coat needs", "zzz", [glow()]);
    expect(fake.said.map((s) => s.text)).toEqual(["Installed the mod and turned it on", "Got GlowFX, which Coat needs"]);
    expect(last().buttons).toEqual(["View mod"]);
  });
  it("is named, so the player can find it", async () => {
    mod("Hat");
    await after.afterInstall("Installed GlowFX", "zzz", [glow()]);
    expect(last().text).toBe("Installed GlowFX");
  });
});

describe("several installs in a run", () => {
  const install = async (id: string, who: string | null) => after.afterInstall(`Installed ${id}`, "zzz", [mod(id, who)]);

  it("say that a character wears one skin when one of them took another's place", async () => {
    mod("Old", "Jane Doe");
    fake.mods[0]!.enabled = true;
    await install("A", "Ellen Joe");
    fake.left = 2;
    await install("B", "Ellen Joe");
    expect(last().text).toBe("Installed 2 of 4 mods. A character wears one skin, so the newest of each is on");
    await install("C", "Ellen Joe");
    fake.left = 0;
    // a skin that was there before is no part of the run
    await install("D", "Jane Doe");
    expect(last().text).toBe("Installed 4 mods. A character wears one skin, so the newest of each is on. 1 other skin went off");
    expect(fake.said).toHaveLength(1);
  });

  it("count the ones that are on when none did", async () => {
    mod("Old", "Jane Doe");
    fake.mods[0]!.enabled = true;
    await install("A", "Ellen Joe");
    await install("B", "Jane Doe");
    expect(last().text).toBe("Installed 2 mods and turned them on. 1 other skin went off");
  });
});

describe("a mod that goes in while the game runs", () => {
  const install = (id: string, who: string) => after.afterInstall(`Installed ${id}`, "zzz", [mod(id, who)]);
  it("says how it gets loaded, alone and in a run, the first mod too", async () => {
    Object.assign(fake, { needs: "Press F10 in the game to load it", game: { id: "zzz", doing: "running" } });
    await install("A", "Ellen Joe");
    expect(last().text).toBe("Installed the mod and turned it on. Press F10 in the game to load it");
    expect(last().buttons).toEqual(["Load it now", "View mod"]);
    await install("B", "Jane Doe");
    expect(last().text).toBe("Installed 2 mods and turned them on. Press F10 in the game to load it");
    expect(last().buttons[0]).toBe("Load it now");
    expect(fake.said).toHaveLength(1);
  });
});

describe("a mod that needs another one", () => {
  const lacks = "Installed Coat for Ellen Joe. The mod also needs Hat Pack, which you don't have";
  it("is named, with the button that gets the other one", async () => {
    fake.rows = [{ id: 3, state: "done", modIds: ["Coat"], next: { do: "getMod", id: 7, name: "Hat Pack" } }];
    await after.afterInstall(lacks, "zzz", [mod("Coat", "Ellen Joe")]);
    expect(last().text).toBe("Installed Coat and turned it on. The mod also needs Hat Pack, which you don't have");
    expect(last().buttons).toEqual(["Get that mod", "View mod"]);
    last().run[0]!();
    expect(fake.got).toEqual([7]);
  });
  it("is counted in a run, first or last, with the way to its card", async () => {
    mod("Old");
    await after.afterInstall("Installed A", "zzz", [mod("A")]);
    fake.rows = [{ id: 3, state: "done", modIds: ["Coat"], next: { do: "getMod", id: 7, name: "Hat Pack" } }, { id: 4, state: "done", modIds: ["Skirt"], next: { do: "getMod", id: 8, name: "Belt" } }];
    await after.afterInstall(lacks, "zzz", [mod("Coat", "Ellen Joe", 77)]);
    await after.afterInstall("Installed B", "zzz", [mod("B")]);
    expect([fake.said.length, last().text, last().buttons]).toEqual([1, "Installed 3 mods and turned them on. 1 needs something else", ["See it"]]);
    last().run[0]!();
    expect(fake.went).toEqual([{ view: "library", tab: "problems", section: "mod:Coat" }]);
    // only its page asks for the other mod
    fake.cards = [];
    await last().run[0]!();
    expect(fake.went.pop()).toEqual({ view: "browse", modId: 77 });
    await after.afterInstall("Installed Skirt. The mod also needs Belt, which you don't have", "zzz", [mod("Skirt")]);
    expect([last().text, last().buttons]).toEqual(["Installed 4 mods and turned them on. 2 need something else", ["See them"]]);
    last().run[0]!();
    expect(fake.went[1]).toMatchObject({ view: "library", tab: "problems" });
  });
  it("starts a run as well", async () => {
    mod("Old");
    fake.rows = [{ id: 3, state: "done", modIds: ["Coat"], next: { do: "getMod", id: 7, name: "Hat Pack" } }];
    await after.afterInstall(lacks, "zzz", [mod("Coat", "Ellen Joe")]);
    expect(last().buttons).toEqual(["Get that mod", "View mod"]);
    await after.afterInstall("Installed A. Made for an older game version, and looks broken until you try the fix", "zzz", [mod("A")]);
    expect(last().text).toBe("Installed 2 mods and turned them on. 1 needs something else. 1 is for an older game version and can look broken");
    expect([fake.said.length, last().buttons]).toEqual([1, ["See them"]]);
  });
  it("says what else there is to know after what happened", async () => {
    mod("Old");
    await after.afterInstall("Installed Coat. Toggles of Coat work only while the character is on screen", "zzz", [mod("Coat")]);
    expect(last().text).toBe("Installed the mod and turned it on. The mod's toggles work only while the character is on screen");
  });
});
