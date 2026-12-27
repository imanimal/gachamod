import { beforeEach, describe, expect, it, vi } from "vitest";
import type { GameState, QueueItem } from "./api";

const fake = vi.hoisted(() => ({ games: [] as unknown[], items: [] as unknown[], retried: [] as number[] }));
vi.mock("./store", () => ({ allGames: () => fake.games, setGames: (l: unknown[]) => { fake.games = l; }, go: () => {}, onRoute: () => () => {} }));
vi.mock("../ui/toast", () => ({ toast: () => 0 }));
vi.mock("./prefs", () => ({ jsonPref: <T,>(_: string, first: T) => { let v = first; return { get: () => v, set: async (n: T) => { v = n; } }; } }));
vi.mock("./api", async (real) => ({ ...(await real<typeof import("./api")>()), queue: { get: async () => ({ items: fake.items }), retryMany: async (ids: number[]) => { fake.retried.push(...ids); } } }));

const { forgetNo, installKept, isKept, lackOf, pickNext, picksNow, saidNo, sayNo, tellKept, waitsFor, wasTold } = await import("./needs");

const game = (p: Partial<GameState>) => ({ id: "gi", name: "Genshin Impact", xxmi: true, installed: false, gameDir: null, modsDir: null, ...p }) as GameState;
const row = (id: number, state: string, message = "") => ({ id, state, message, req: { game: "gi", gbModId: id } }) as unknown as QueueItem;
// as gacha-core games.rs words it (not_set_up, mods_gone)
const NO_LOADER = "Genshin Impact has no mod loader folder yet. Settings, Games installs the mod loader or finds the folder";
const GONE = "Genshin Impact has no Mods folder at D:\\Mods right now. If it's on a drive that isn't plugged in, plug it in. Otherwise pick it again, or install the mod loader again";

beforeEach(() => { fake.games = []; fake.items = []; fake.retried = []; forgetNo("gi"); });

describe("what a game lacks", () => {
  it("is nothing once it has a Mods folder", () => expect(lackOf(game({ gameDir: "C:\\G", modsDir: "C:\\G\\Mods" }))).toBeNull());
  it("is the loader when the game is here and XXMI has one", () => expect(lackOf(game({ gameDir: "C:\\G", installed: true }))).toBe("loader"));
  it("is the game when nobody knows where it is", () => expect(lackOf(game({}))).toBe("game"));
  it("is a loader of its own for games XXMI doesn't have", () => expect(lackOf(game({ id: "pgr", xxmi: false, gameDir: "C:\\P" }))).toBe("own"));
  it("is only the game for one that loads its mods itself", () => expect(lackOf(game({ id: "sp", xxmi: false }))).toBe("game"));
  it("is the folder that went missing", () => expect(lackOf(game({ xxmi: false, id: "pgr", gameDir: "C:\\P", modsDir: "E:\\Mods", modsMissing: true }))).toBe("gone"));
});

describe("downloads that wait for their game", () => {
  it("are the ones the core had nowhere to put", () => {
    expect(isKept(row(1, "failed", NO_LOADER))).toBe(true);
    expect(isKept(row(1, "failed", GONE))).toBe(true);
    expect(isKept(row(1, "failed", "GameBanana doesn't have this file anymore. Pick another file on the mod's page"))).toBe(false);
    expect(isKept(row(1, "done"))).toBe(false);
  });
  it("go in once the game can take them, and only those", async () => {
    fake.items = [row(1, "failed", NO_LOADER), row(2, "failed", "Cancelled"), row(3, "waiting")];
    fake.games = [game({ gameDir: "C:\\G" })];
    await installKept();
    expect(fake.retried).toEqual([]);
    fake.games = [game({ gameDir: "C:\\G", modsDir: "C:\\G\\Mods" })];
    await installKept();
    expect(fake.retried).toEqual([1]);
  });
});

describe("keeping the mod for later", () => {
  const rows = () => [row(1, "failed", NO_LOADER), row(2, "failed", "Cancelled"), row(3, "done"), row(4, "downloading"), { ...row(5, "waiting"), req: { game: "zzz", gbModId: 5 } } as unknown as QueueItem];
  it("names what is here or on its way for that game", () => expect(waitsFor(rows(), "gi").map((i) => i.id)).toEqual([4, 1]));
  it("is said once: not again when that download ends", () => {
    tellKept(waitsFor(rows(), "gi"));
    expect([wasTold(4), wasTold(4), wasTold(3)]).toEqual([true, false, false]);
  });
});

describe("which parts to install", () => {
  it("is asked at once only for the game that was just set up, and not for long", () => {
    vi.useFakeTimers();
    expect(picksNow("gi")).toBe(false);
    pickNext("gi");
    expect([picksNow("gi"), picksNow("zzz")]).toEqual([true, false]);
    vi.advanceTimersByTime(31_000);
    expect(picksNow("gi")).toBe(false);
    vi.useRealTimers();
  });
});

describe("a no", () => {
  it("counts for its game and place until it's taken back", () => {
    sayNo("gi", "play");
    expect([saidNo("gi", "play"), saidNo("gi", "install"), saidNo("zzz", "play")]).toEqual([true, false, false]);
    sayNo("gi", "install");
    forgetNo("gi", "play");
    expect([saidNo("gi", "play"), saidNo("gi", "install")]).toEqual([false, true]);
    forgetNo("gi");
    expect(saidNo("gi", "install")).toBe(false);
  });
});
