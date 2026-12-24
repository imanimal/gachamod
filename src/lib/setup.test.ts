import { beforeEach, describe, expect, it, vi } from "vitest";

const fake = vi.hoisted(() => ({
  asked: [] as Array<{ kind: "folder" | "exe"; from?: string }>,
  picks: [] as Array<string | null>,
  saved: [] as unknown[],
  refuse: null as string | null,
  toasts: [] as Array<{ text: string; action?: { label: string; run: () => void | Promise<void> } }>,
  game: { id: "pgr", name: "Punishing: Gray Raven", gameDir: null, importerDir: "D:\\Loader", modsDir: "D:\\Loader\\Mods", viaXxmi: false },
}));

vi.mock("./api", () => ({
  dialogs: {
    pickFolder: async () => { fake.asked.push({ kind: "folder" }); return fake.picks.shift() ?? null; },
    pickFiles: async (o: { defaultPath?: string; extensions?: string[] }) => {
      expect(o.extensions).toEqual(["exe"]);
      fake.asked.push({ kind: "exe", from: o.defaultPath });
      const p = fake.picks.shift();
      return p ? [p] : null;
    },
  },
  games: { setPaths: async (_: string, paths: { gameDir: string }) => {
    if (fake.refuse && !paths.gameDir.endsWith(".exe")) throw { kind: "invalid", message: fake.refuse };
    fake.saved.push(paths);
    return [fake.game];
  } },
  xxmi: {},
  errorText: (e: { message: string }) => e.message,
  errorEnglish: (e: { message: string }) => e.message,
}));
vi.mock("./store", () => ({ allGames: () => [fake.game], go: () => {}, setGames: () => {} }));
vi.mock("./tauri", () => ({ held: () => () => {} }));
vi.mock("./games", () => ({ gameName: (g: { name: string }) => g.name }));
vi.mock("../ui/toast", () => ({ toast: (text: string, _: boolean, action?: { label: string; run: () => void }) => { fake.toasts.push({ text, action }); } }));
vi.mock("./i18n", () => ({ t: (s: string) => s, tn: (_: number, __: string, many: string) => many }));

import { pickGameFolder } from "./setup";

const NONE = "There's no PGR.exe in that folder. Pick the folder Punishing: Gray Raven is installed in";

describe("a folder without the game in it", () => {
  beforeEach(() => { fake.asked = []; fake.picks = []; fake.saved = []; fake.toasts = []; vi.stubGlobal("window", { __TAURI_INTERNALS__: {} }); });

  it("offers to pick the exe there and then, and saves the game by it", async () => {
    fake.refuse = `${NONE}, or the game's exe if it has another name`;
    fake.picks = ["D:\\PGR CN", "D:\\PGR CN\\PGR CN.exe"];
    expect(await pickGameFolder("pgr")).toBe(false);
    expect(fake.toasts.map((x) => [x.text, x.action?.label])).toEqual([[fake.refuse, "Pick the exe"]]);
    await fake.toasts[0]!.action!.run();
    expect(fake.asked).toEqual([{ kind: "folder" }, { kind: "exe", from: "D:\\PGR CN" }]);
    // the other folders stay as they are
    expect(fake.saved).toEqual([{ gameDir: "D:\\PGR CN\\PGR CN.exe", importerDir: "D:\\Loader", modsDir: "D:\\Loader\\Mods", viaXxmi: false }]);
    expect(fake.toasts).toHaveLength(1);
  });

  it("offers nothing for a game XXMI Launcher starts, where another exe can't be set here", async () => {
    fake.refuse = NONE;
    fake.picks = ["D:\\Empty"];
    expect(await pickGameFolder("pgr")).toBe(false);
    expect(fake.toasts).toEqual([{ text: NONE, action: undefined }]);
  });
});
