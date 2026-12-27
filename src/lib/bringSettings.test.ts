// Tests for the settings that come from another mod manager: their words, and the ones this window keeps itself.
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { migrate, type MigrateResult, type TakenSetting } from "./api";
import { bringInAll, foundText, recordBringIn, resultText, type Found } from "./bringIn";
import { eachOnce, importFrom, leftText, openHere, settingsText, undoImport } from "./bringSettings";

// the page isn't drawn here: only what it keeps counts
vi.mock("./theme", async (real) => ({ ...await real<typeof import("./theme")>(), setSchemeMode: (m: string) => { if (m === "system") localStorage.removeItem("gm.schemeMode"); else localStorage.setItem("gm.schemeMode", m); } }));

const s = (what: string, value = "", count = 1, key?: string): TakenSetting => ({ what, value, count, ...(key ? { key } : {}) });
const zoom = s("zoom", "1.25", 1, "gm.zoom"), scheme = s("scheme", "dark", 1, "gm.schemeMode"), light = s("scheme", "light", 1, "gm.schemeMode");
const result = (settings: TakenSetting[], window: Array<[string, string]>): MigrateResult =>
  ({ manager: "Aurora Launcher", added: [], profiles: [], notes: [], downloads: [], settings, undo: { game: "sp", manager: "aurora", placed: [], profiles: [], sidecars: [], turnedOff: [], settings: { keys: [], window, files: [], xxmiArgs: null } } });

let store: Map<string, string>;
beforeEach(() => {
  store = new Map();
  vi.stubGlobal("localStorage", { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, v), removeItem: (k: string) => void store.delete(k) });
  vi.stubGlobal("window", new EventTarget());
  vi.stubGlobal("document", { documentElement: { style: { setProperty: () => {}, removeProperty: () => {}, getPropertyValue: () => "" }, dataset: {} } });
});
afterEach(() => { vi.unstubAllGlobals(); vi.restoreAllMocks(); });

describe("settings of another manager", () => {
  it("never makes the window light", async () => {
    vi.spyOn(migrate, "import").mockResolvedValue(result([light, zoom], [["gm.schemeMode", "light"], ["gm.zoom", "1.25"]]));
    const r = await importFrom("sp", "aurora", { mode: "copy" });
    expect([store.has("gm.schemeMode"), r.settings, r.undo.settings!.window]).toEqual([false, [zoom], [["gm.zoom", "1.25"]]]);
  });

  it("offers only what would change something", () => {
    store.set("gm.zoom", "0.9");
    expect(openHere([s("language", "en"), s("language", "ja"), zoom, light, scheme])).toEqual([s("language", "ja"), scheme]);
    expect(openHere(undefined)).toEqual([]);
  });

  it("says each kind once, in plain words", () => {
    expect(settingsText([s("language", "ja"), zoom, s("hidden", "a, b", 2), s("hidden", "c", 1), s("language", "ko"), s("unknown")]))
      .toBe("Settings that come along: the language (日本語, from the next start), a zoom of 125%, and 3 hidden characters.");
    expect(settingsText([s("reshade", "Look", 1)])).toBe("Settings that come along: 1 ReShade preset. ReShade and OptiScaler stay off until you turn them on in Settings.");
    expect(settingsText([])).toBe("");
    expect(eachOnce([s("creators", "a", 1), s("creators", "b", 2)])).toEqual([s("creators", "a", 3)]);
    expect(leftText(["commands", "pinned", "nobody knows this one"])).toBe("Not brought over: commands and pinned characters.");
    expect(leftText([])).toBe("");
  });

  it("takes the window's own only where it has none, and Undo leaves one changed since", async () => {
    store.set("gm.zoom", "0.9");
    vi.spyOn(migrate, "import").mockResolvedValue(result([zoom, scheme, s("hideAdult", "hide")], [["gm.zoom", "1.25"], ["gm.schemeMode", "dark"]]));
    vi.spyOn(migrate, "undo").mockResolvedValue([]);
    const r = await importFrom("sp", "aurora", { mode: "copy" });
    expect(r.settings).toEqual([scheme, s("hideAdult", "hide")]);
    expect(r.undo.settings!.window).toEqual([["gm.schemeMode", "dark"]]);
    expect([store.get("gm.zoom"), store.get("gm.schemeMode")]).toEqual(["0.9", "dark"]);
    await undoImport(r.undo);
    expect([store.get("gm.zoom"), store.has("gm.schemeMode")]).toEqual(["0.9", false]);
    store.set("gm.schemeMode", "light");
    await undoImport(r.undo);
    expect(store.get("gm.schemeMode")).toBe("light");
  });

  it("brings in a manager that has only settings, with launch arguments only when ticked", async () => {
    const found: Found = { game: "sp", kind: "other", id: "aurora", name: "Aurora Launcher", mods: 0, presets: 0, inside: 0, details: 0, settings: [zoom], args: "-dx11", bytes: 0, running: false };
    expect(foundText([found])).toBe("Settings that come along: a zoom of 125%.");
    const run = vi.spyOn(migrate, "import").mockImplementation(() => Promise.resolve(result([zoom], [["gm.zoom", "1.25"]])));
    const r = await bringInAll([found]);
    expect(run.mock.calls[0]![2]).toMatchObject({ mode: "copy", args: false, lang: "en" });
    expect(resultText(r)).toBe("Settings brought in: a zoom of 125%.");
    expect(store.get("gm.zoom")).toBe("1.25");
    expect(recordBringIn(r, [found])).not.toBeNull();
    await bringInAll([found], undefined, true);
    expect(run.mock.calls[1]![2]).toMatchObject({ args: true });
  });
});
