import { describe, expect, it, vi } from "vitest";

const at = vi.hoisted(() => ({ route: {} as { view: string; modId?: string | number } }));
vi.mock("./store", () => ({ currentRoute: () => at.route, currentGame: () => ({ id: "zzz" }), go: () => {} }));
vi.mock("./i18n", () => ({ t: (s: string) => s }));
vi.mock("../screens/library/reveal", () => ({ showModIdInMods: () => {} }));
const { viewMod } = await import("./toastGo");

describe("View mod on a message", () => {
  const label = (route: typeof at.route) => { at.route = route; return viewMod("zzz", "a1b2", 77)?.label; };
  it("is there, except where the mod is open already", () => {
    expect(label({ view: "browse" })).toBe("View mod");
    expect(label({ view: "browse", modId: 78 })).toBe("View mod");
    // its details in Mods, and its page over any view
    expect(label({ view: "library", modId: "a1b2" })).toBeUndefined();
    expect(label({ view: "browse", modId: 77 })).toBeUndefined();
    expect(label({ view: "home", modId: 77 })).toBeUndefined();
  });
});
