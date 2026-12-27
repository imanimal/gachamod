// The question about a key another app has too ("Medal takes a screenshot on F7"): in a game only once the skin menu really opens there,
// and never beside another message or over a window.
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { GameNow } from "../../lib/api";

const at = vi.hoisted(() => ({ asked: 0, busy: false, menuGames: ["zzz"], now: (_: unknown) => {}, state: (_: unknown) => {} }));
vi.mock("../../lib/api", () => ({
  errorText: String, shell: {},
  games: { onNow: async (f: typeof at.now) => { at.now = f; return () => {}; }, onState: async (f: typeof at.state) => { at.state = f; return () => {}; } },
  otherKeys: { clashes: async () => [{ menuGames: at.menuGames, keyListGames: [] }], ask: async () => [{ app: "Medal", does: "takes a screenshot", key: "F7", suggestion: "F9", menuGames: at.menuGames, keyListGames: [] }] },
}));
vi.mock("../../lib/tauri", () => ({ isMenuWindow: () => false, held: () => () => {} }));
vi.mock("../../lib/store", () => ({ go: () => {} }));
vi.mock("../../lib/history", () => ({ record: () => {}, toastUndo: () => {} }));
vi.mock("../../ui/toast", () => ({ toast: () => { at.asked += 1; } }));
vi.mock("../first/state", () => ({ firstPage: () => false }));
vi.mock("./data", () => ({ liveReady: () => true, reloadLive: async () => {} }));

const { watchKeyClashes } = await import("./otherKeys");
const now = (over: Partial<GameNow> | null, game = "zzz") => at.now({ game, now: over && { without: null, menu: "F7", menuKnown: false, menuBlocked: false, admin: false, ...over } });
const minutes = (n: number) => vi.advanceTimersByTimeAsync(n * 60_000);

beforeEach(async () => {
  vi.useFakeTimers();
  vi.stubGlobal("window", globalThis);
  vi.stubGlobal("document", { querySelector: () => (at.busy ? {} : null) });
  // the question when gachamod itself starts is out of the way
  Object.assign(at, { busy: true, menuGames: ["zzz"] });
  watchKeyClashes();
  await minutes(1);
  Object.assign(at, { asked: 0, busy: false });
});
afterEach(() => { vi.useRealTimers(); vi.unstubAllGlobals(); });

it("asks once in a run, after it's clear that the mods are in the game", async () => {
  now({}); await vi.advanceTimersByTimeAsync(20_000); expect(at.asked).toBe(0);
  await minutes(1); expect(at.asked).toBe(1);
  now({ menuKnown: true }); await minutes(5); expect(at.asked).toBe(1);
  at.state({ game: "zzz", running: false }); at.state({ game: "zzz", running: true }); now({}); await minutes(2); expect(at.asked).toBe(2);
});
it("never asks in a game without the menu: started elsewhere, without mods, or another game's key", async () => {
  now({}); await vi.advanceTimersByTimeAsync(40_000); now({ menu: null, without: "outside" }); await minutes(5);
  now({ menu: null }, "gi"); await minutes(5);
  now({}, "hsr"); await minutes(5);
  expect(at.asked).toBe(0);
});
it("waits for another start while a message shows or a window is open", async () => {
  now({}); at.busy = true; await minutes(2); at.busy = false; await minutes(5);
  expect(at.asked).toBe(0);
});
