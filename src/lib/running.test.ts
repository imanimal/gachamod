import { beforeEach, describe, expect, it, vi } from "vitest";

const at = vi.hoisted(() => ({ games: [] as unknown[], waiting: [] as string[], reloaded: [] as string[], heard: [] as Array<(p: { game: string; waiting: boolean }) => void>, said: [] as unknown[], items: [] as unknown[] }));
vi.mock("./api", () => ({
  settings: { get: async () => null, set: async () => {} },
  dev: { onReloadWaiting: async (f: (p: { game: string; waiting: boolean }) => void) => { at.heard.push(f); return () => {}; }, reloadWaiting: async () => at.waiting, reload: async (g: string) => { at.reloaded.push(g); } },
  errorText: (e: unknown) => String(e),
  queue: { get: async () => ({ items: at.items }) },
}));
vi.mock("./store", () => ({ allGames: () => at.games, currentGame: () => at.games[0], useGames: () => at.games, go: () => {}, reloadKeyOf: () => "F10" }));
vi.mock("./history", () => ({ record: () => ({}) }));
vi.mock("./where", () => ({ place: () => ({}), settingPlace: () => ({}) }));
vi.mock("./search", () => ({ registerCommands: () => {} }));
vi.mock("../ui/toast", () => ({ toast: (text: string, _: unknown, act?: { label: string }) => { at.said.push([text, act?.label]); } }));

import type { GameNow, GameState } from "./api";
import { loadInstallsPref } from "./prefs";
import { autoReloadPref, needsReload, reloadInGame, stillNeeds } from "./reload";
import { runningNow } from "./running";

const now: GameNow = { without: null, modsIn: true, menu: "F7", menuKnown: false, menuBlocked: false, admin: false };
const game = (g: Partial<GameState>) => { at.games = [{ id: "zzz", name: "Zenless Zone Zero", running: true, enabledCount: 3, now, ...g }]; };
const first0 = () => { void loadInstallsPref.set(false); };
beforeEach(() => { at.waiting = []; at.reloaded = []; game({}); });

describe("a running game without mods", () => {
  it("is one only with mods on, and only while it runs", () => {
    game({ now: { ...now, without: "outside" } });
    expect(runningNow("zzz")?.without).toBe("outside");
    game({ now: { ...now, without: "outside" }, enabledCount: 0 });
    expect(runningNow("zzz")?.without).toBe(null);
    game({ now: { ...now, without: "outside" }, running: false });
    expect(runningNow("zzz")).toBe(null);
  });
  it("isn't said before the core knows", () => {
    game({ now: null });
    expect(runningNow("zzz")).toEqual({ without: null, modsIn: false, menuKey: null, menuKnown: false, menuBlocked: false, keysBlocked: false });
  });
});

describe("the end of a message about mods that changed", () => {
  const says = async (many = false) => { const n = await stillNeeds((at.games[0] as GameState).id, many); return n && [n.say("Installed the mod and turned it on"), n.act?.label]; };
  it("says nothing for a closed game, or one that shows it already", async () => {
    expect(await says()).toBe(null);
    at.waiting = ["zzz"];
    game({ running: false });
    expect(await says()).toBe(null);
  });
  it("names the key and loads it", async () => {
    at.waiting = ["zzz"];
    expect(await says()).toEqual(["Installed the mod and turned it on. Press F10 in the game to load it", "Load it now"]);
    expect(await says(true)).toEqual(["Installed the mod and turned it on. Press F10 in the game to load them", "Load them now"]);
    await (await stillNeeds("zzz"))!.act!.run();
    expect(at.reloaded).toEqual(["zzz"]);
  });
  it("loads by itself with \"Always load\" ticked, once and only when every download is done", async () => {
    vi.useFakeTimers();
    vi.stubGlobal("window", globalThis);
    vi.stubGlobal("location", { hash: "" });
    try {
      at.waiting = ["zzz"];
      at.heard.forEach((f) => f({ game: "zzz", waiting: true }));
      const row = (state: string, more = {}) => ({ req: { game: "zzz" }, state, ...more });
      at.items = [row("done"), row("downloading"), row("waiting", { paused: { received: 1, total: 2 } })];
      const first = (await stillNeeds("zzz"))!;
      expect(first.tick!.label).toBe("Always load");
      first.tick!.change(true);
      expect(loadInstallsPref.get()).toBe(true);
      expect(await says()).toEqual(["Installed the mod and turned it on. Loading it in the game", undefined]);
      await vi.advanceTimersByTimeAsync(5000);
      expect(at.reloaded).toEqual([]);
      at.items = [row("done"), row("done"), row("waiting", { paused: { received: 1, total: 2 } })];
      expect(await says(true)).toEqual(["Installed the mod and turned it on. Loading them in the game", undefined]);
      await vi.advanceTimersByTimeAsync(5000);
      expect(at.reloaded).toEqual(["zzz"]);
      // the game has them, or was closed meanwhile
      at.heard.forEach((f) => f({ game: "zzz", waiting: false }));
      at.waiting = [];
      first.tick!.change(true);
      await vi.advanceTimersByTimeAsync(5000);
      expect(at.reloaded).toEqual(["zzz"]);
    } finally { first0(); vi.useRealTimers(); vi.unstubAllGlobals(); }
  });
  it("offers no restart in the menu over the game, which goes away with it", async () => {
    vi.stubGlobal("window", globalThis);
    vi.stubGlobal("location", { hash: "#overlay" });
    try { game({ now: { ...now, without: "outside" } }); expect((await stillNeeds("zzz"))!.act).toBeUndefined(); } finally { vi.unstubAllGlobals(); }
  });
  it("in the open menu over the game says it's coming by itself, with the same tickbox", async () => {
    vi.stubGlobal("window", globalThis);
    vi.stubGlobal("location", { hash: "#overlay" });
    let open = true;
    vi.stubGlobal("document", { hasFocus: () => open });
    try {
      at.waiting = ["zzz"];
      expect(await says()).toEqual(["Installed the mod and turned it on. Loading it in the game", undefined]);
      expect((await stillNeeds("zzz"))!.tick!.label).toBe("Always load");
      // the menu closed before the download was done
      open = false;
      expect(await says()).toEqual(["Installed the mod and turned it on. Press F10 in the game to load it", "Load it now"]);
      // "Reload automatically" is off
      open = true;
      await autoReloadPref("zzz").set(false);
      expect(await says()).toEqual(["Installed the mod and turned it on. Press F10 in the game to load it", "Load it now"]);
    } finally { await autoReloadPref("zzz").set(true); vi.unstubAllGlobals(); }
  });
  it("only says it for an install of the other window, which loads it", async () => {
    vi.useFakeTimers();
    vi.stubGlobal("window", globalThis);
    vi.stubGlobal("location", { hash: "#overlay" });
    vi.stubGlobal("document", { hasFocus: () => true });
    try {
      at.waiting = ["zzz"];
      at.items = [];
      await loadInstallsPref.set(true);
      expect((await stillNeeds("zzz", false, "new"))!.say("Installed the mod")).toBe("Installed the mod. Loading it in the game");
      await vi.advanceTimersByTimeAsync(3000);
      expect(at.reloaded).toEqual([]);
      // its own new files load, also the first time, before this window heard of anything that waits
      await stillNeeds("zzz");
      await vi.advanceTimersByTimeAsync(3000);
      expect(at.reloaded).toEqual(["zzz"]);
      // without "Always load" new files of a mod wait, and say so
      await loadInstallsPref.set(false);
      expect((await stillNeeds("zzz", false, "files"))!.say("Updated the mod")).toBe("Updated the mod. Press F10 in the game to load it");
    } finally { first0(); vi.useRealTimers(); vi.unstubAllGlobals(); }
  });
  it("offers a restart as administrator where gachamod can't press keys", async () => {
    at.waiting = ["zzz"];
    game({ now: { ...now, admin: true } });
    expect(await says()).toEqual(["Installed the mod and turned it on. Press F10 in the game to load it", "Restart as administrator"]);
  });
  it("waits for the next start in a game that reads mods then", async () => {
    game({ id: "sp", name: "Silver Palace" });
    at.waiting = ["sp"];
    expect(await says()).toEqual(["Installed the mod and turned it on. Shows when the game starts again", "Close it and play"]);
  });
  it("says a game without its loader won't show it", async () => {
    at.waiting = ["zzz"];
    game({ now: { ...now, without: "outside" } });
    expect(await says()).toEqual(["Installed the mod and turned it on. Zenless Zone Zero runs without mods right now", "Restart with mods"]);
    game({ now: { ...now, without: "old" } });
    expect(await says()).toEqual(["Installed the mod and turned it on. Zenless Zone Zero runs without mods right now", undefined]);
  });
});

describe("the reload key while a game runs without its mods", () => {
  it("is nowhere asked for, and pressing it here says what helps", async () => {
    expect(needsReload("zzz")).toBe(null);
    at.heard.forEach((f) => f({ game: "zzz", waiting: true }));
    expect(needsReload("zzz")).toBe("reload");
    game({ now: { ...now, without: "loader" } });
    expect(needsReload("zzz")).toBe(null);
    await reloadInGame();
    expect([at.reloaded, at.said]).toEqual([[], [["Running without mods", "Restart with mods"]]]);
  });
});
