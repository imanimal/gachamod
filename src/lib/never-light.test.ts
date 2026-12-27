// Nobody on a dark Windows gets a light window they didn't pick: not from a theme whose own menus are light, not in the
// first frame, not in setup.
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { schemeOf } from "../setup/look";
import { schemeChoiceFor, schemeMode, themeAttrs, validateCustomTheme } from "./theme";
import { THEMES } from "./theme-info";
import indexPage from "../../index.html?raw";

let store: Map<string, string>;
let light = false;
const root = { dataset: {} as Record<string, string>, attrs: {} as Record<string, string>, style: { setProperty: () => {}, removeProperty: () => {}, getPropertyValue: () => "" },
  setAttribute(k: string, v: string) { this.attrs[k] = v; }, removeAttribute(k: string) { delete this.attrs[k]; }, getAttribute(k: string) { return this.attrs[k] ?? null; } };
beforeEach(() => {
  store = new Map(); light = false; root.attrs = {};
  const matchMedia = (q: string) => ({ matches: q.includes("light") ? light : false, addEventListener: () => {}, removeEventListener: () => {} });
  vi.stubGlobal("localStorage", { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, v), removeItem: (k: string) => void store.delete(k) });
  vi.stubGlobal("matchMedia", matchMedia);
  vi.stubGlobal("window", Object.assign(new EventTarget(), { matchMedia }));
  vi.stubGlobal("location", { hash: "" });
  vi.stubGlobal("document", { documentElement: root, createElement: () => ({ setAttribute: () => {} }), querySelector: () => null, getElementById: () => null, head: { appendChild: () => {} } });
});
afterEach(() => vi.unstubAllGlobals());

/** The script in index.html that paints the first frame. */
function firstFrame(): string {
  const script = /window\.gmPaint = function \(\) \{[\s\S]*?\n      \};/.exec(indexPage.replace(/\r\n/g, "\n"))![0];
  new Function(`${script}; window.gmPaint();`)();
  return root.attrs["data-scheme"]!;
}
const GAMES = ["", "gi", "hsr", "zzz", "ww", "ef", "pp", "hi3", "sp", "nte", "pgr"];

describe("light only on a light Windows, or when it is picked", () => {
  it("every theme is dark on a dark Windows", () => {
    expect(schemeMode()).toBe("system");
    for (const th of THEMES) {
      expect(th.schemes, th.id).toContain("dark");
      expect(schemeChoiceFor(th.id), th.id).toBe("system");
      expect(themeAttrs(th.id)["data-scheme"], th.id).toBe("dark");
      expect(schemeOf({ theme: th.id, source: "link" }), th.id).toBe("dark");
      expect(validateCustomTheme({ name: "Mine", base: th.id }).theme!.scheme, th.id).toBe("system");
    }
  });

  it("the first frame is dark too, also with a light one left from before", () => {
    for (const g of GAMES) {
      store = new Map([["gm.game", g]]);
      expect(firstFrame(), g).toBe("dark");
      store.set("gm.paint", JSON.stringify({ game: g, theme: "gi", scheme: "light", choice: "light", accent: "", full: false, vars: {}, custom: null }));
      expect(firstFrame(), g).toBe("dark");
    }
  });

  it("setup asks Windows again when the app followed it", () => {
    expect(schemeOf({ theme: "gi", scheme: "light", choice: "system" })).toBe("dark");
    expect(schemeOf({ theme: "gi", scheme: "light", choice: "light" })).toBe("light");
  });

  it("a light Windows and a pick still count", () => {
    light = true;
    expect(themeAttrs("nte")["data-scheme"]).toBe("light");
    expect(firstFrame()).toBe("light");
    light = false;
    store.set("gm.schemeMode", "light");
    expect(themeAttrs("nte")["data-scheme"]).toBe("light");
    expect(firstFrame()).toBe("light");
    store.set("gm.schemeMode", "game"); store.set("gm.game", "gi");
    expect([schemeChoiceFor("gi"), schemeChoiceFor("hsr"), firstFrame()]).toEqual(["light", "dark", "light"]);
  });
});
