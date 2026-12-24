import { beforeEach, describe, expect, it, vi } from "vitest";

const backend = vi.hoisted(() => {
  const saved = new Map<string, string>();
  return { saved, get: async (k: string) => saved.get(k) ?? null, set: async (k: string, v: string) => { saved.set(k, v); } };
});
vi.mock("./api", () => ({
  settings: { get: backend.get, set: backend.set },
  dev: { onReloadWaiting: async () => () => {}, reloadWaiting: async () => [], reload: async () => {} },
  errorText: (e: unknown) => String(e),
}));
vi.mock("./store", () => ({ allGames: () => [], currentGame: () => null, useGames: () => [], go: () => {} }));
vi.mock("./history", () => ({ record: () => ({}) }));
vi.mock("./where", () => ({ place: () => ({}), settingPlace: () => ({}) }));
vi.mock("./search", () => ({ registerCommands: () => {} }));
vi.mock("../ui/toast", () => ({ toast: () => {} }));
vi.mock("./i18n", () => ({
  english: (s: string) => s,
  t: (s: string, v?: Record<string, string>) => s.replace(/\{(\w+)\}/g, (_, k: string) => v?.[k] ?? `{${k}}`),
}));

import { autoReloadOf, autoReloadPref, waitingLine } from "./reload";

describe("automatic reload is on until it is turned off", () => {
  beforeEach(() => { backend.saved.clear(); });

  it("is on for an install that never changed it", async () => {
    const p = autoReloadPref("zzz");
    await p.ready;
    expect(p.get()).toBe(true);
  });

  it("stays off for a player who turned it off", async () => {
    backend.saved.set("gi.autoReload", "0");
    const p = autoReloadPref("gi");
    await p.ready;
    expect(p.get()).toBe(false);
  });

  it("only a saved 0 is off", () => {
    expect(autoReloadOf("1")).toBe(true);
    expect(autoReloadOf("0")).toBe(false);
    expect(autoReloadOf("")).toBe(true);
    expect(autoReloadOf("yes")).toBe(true);
  });
});

describe("the steady line", () => {
  it("asks for the game's own key when nothing presses it", () => {
    expect(waitingLine(false, "F10")).toBe("Press F10 in game to load the change");
  });

  it("says nothing is needed when gachamod presses it", () => {
    expect(waitingLine(true, "F10")).toBe("Changes load when you go back to the game");
  });
});
