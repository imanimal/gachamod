// News from GitHub in the window: who asks, what is checked again after, and new characters in the window's own lists.
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { PatchNews } from "./api";

const fake = vi.hoisted(() => ({
  log: [] as string[],
  news: {} as Partial<PatchNews>,
  /** Held back until a test lets it through. */
  wait: null as Promise<void> | null,
  added: {} as Record<string, unknown>,
  playing: false,
  state: (() => {}) as (p: { game: string; running: boolean }) => void,
}));
vi.mock("./api", () => ({
  patches: {
    refresh: async (force: boolean) => {
      fake.log.push(force ? "ask now" : "ask");
      await fake.wait;
      if ((fake.news as { fails?: boolean }).fails) throw new Error("no answer");
      return { asked: true, fixes: false, characters: false, games: false, votes: false, offline: false, refused: [], at: 5, list: null, ...fake.news };
    },
    characters: async () => fake.added,
  },
  games: { onState: async (cb: typeof fake.state) => { fake.state = cb; return () => {}; } },
}));
vi.mock("./fixes", () => ({ recheckHealth: () => { fake.log.push("check mods"); }, checkHealth: async (g: string) => { fake.log.push(`check ${g}`); } }));
vi.mock("./prefs", () => ({ onlineGameDataPref: { ready: Promise.resolve(), get: () => true } }));
vi.mock("./scan", () => ({ scannedAt: (g: string) => (g === "zzz" ? 1 : undefined), scanMods: async (g: string) => { fake.log.push(`read ${g}`); } }));
vi.mock("./store", () => ({ allGames: () => [{ id: "zzz", running: fake.playing }, { id: "gi" }], emitApp: () => {}, setGames: () => { fake.log.push("games"); } }));
vi.mock("./tauri", () => ({ held: () => () => {} }));

const { checkForNewFixes, refreshPatches, watchPatches } = await import("./patches");
const { outfitsOf, findOutfit } = await import("./outfits");
const { searchNames } = await import("../screens/library/charSearch");

beforeEach(() => { fake.log = []; fake.news = {}; fake.wait = null; });

describe("news from GitHub", () => {
  it("checks the mods again only when there is news", async () => {
    expect(await refreshPatches()).toBe("same");
    expect(fake.log).toEqual(["ask"]);
    fake.news = { fixes: true };
    expect(await refreshPatches()).toBe("new");
    expect(fake.log).toEqual(["ask", "ask", "check mods"]);
    // new answers about fixes stand on the cards, and aren't called new fixes
    fake.news = { votes: true };
    expect(await refreshPatches()).toBe("same");
    expect(fake.log.slice(3)).toEqual(["ask", "check mods"]);
  });

  it("stays quiet without a network, and the button still checks the mods", async () => {
    vi.spyOn(console, "warn").mockImplementation(() => {});
    fake.news = { offline: true };
    expect(await refreshPatches()).toBe("offline");
    (fake.news as { fails?: boolean }).fails = true;
    expect(await checkForNewFixes("zzz")).toBe("offline");
    expect(fake.log).toEqual(["ask", "ask now", "check zzz"]);
  });

  it("a press during a look by itself gets a look of its own, and two presses share one", async () => {
    let go = () => {};
    fake.wait = new Promise((r) => { go = r; });
    const own = refreshPatches(), press = refreshPatches(true), again = refreshPatches(true);
    go();
    await Promise.all([own, press, again]);
    expect(fake.log).toEqual(["ask", "ask now"]);
  });

  it("asks at the start, now and then, and around a game, never in the middle of one", async () => {
    vi.useFakeTimers();
    vi.stubGlobal("window", globalThis);
    try {
      const asked = async (ms = 0) => { await vi.advanceTimersByTimeAsync(ms); return fake.log.splice(0).length; };
      const stop = watchPatches();
      expect(await asked()).toBe(1);
      expect(await asked(10 * 60_000)).toBe(1);
      fake.playing = true;
      fake.state({ game: "zzz", running: true });
      expect(await asked()).toBe(1);
      expect(await asked(60 * 60_000)).toBe(0);
      fake.playing = false;
      fake.state({ game: "zzz", running: false });
      expect(await asked()).toBe(1);
      stop();
      expect(await asked(60 * 60_000)).toBe(0);
    } finally { vi.useRealTimers(); vi.unstubAllGlobals(); }
  });

  it("new characters are found by their other names and have their outfits", async () => {
    expect(searchNames("zzz", "Testa Nova")).toEqual(["Testa Nova"]);
    const before = outfitsOf("zzz", "Belle").length;
    fake.news = { characters: true };
    fake.added = { zzz: { names: [{ name: "Testa Nova", ids: [], aka: ["Mothwing"] }], outfits: [{ character: "Testa Nova", outfits: [{ id: "night-shift", name: "Night Shift", since: null, aka: [] }] }] } };
    await refreshPatches();
    // only the folders that were read this session are read again
    expect(fake.log).toEqual(["ask", "read zzz", "check mods"]);
    expect(searchNames("zzz", "Testa Nova")).toEqual(["Testa Nova", "Mothwing"]);
    expect(findOutfit("zzz", "Testa Nova", "night-shift")?.name).toBe("Night Shift");
    expect(outfitsOf("zzz", "Belle")).toHaveLength(before);
  });
});
