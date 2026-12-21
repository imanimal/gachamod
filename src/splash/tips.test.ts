import { afterEach, describe, expect, it, vi } from "vitest";

const store = new Map<string, string>();
vi.stubGlobal("localStorage", { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, v), removeItem: (k: string) => void store.delete(k) });
const { pickTip } = await import("./tips");
const { openKofi } = await import("../lib/support");

afterEach(() => { store.clear(); vi.restoreAllMocks(); });

describe("pickTip", () => {
  it("shows the Ko-fi tip on about one start in five, never two starts in a row", () => {
    let kofi = 0, last = "";
    for (let i = 0; i < 5000; i++) {
      const tip = pickTip();
      if (tip.id === "kofi") { kofi++; expect(last).not.toBe("kofi"); }
      expect(tip.id).not.toBe(last);
      last = tip.id;
    }
    expect(kofi / 5000).toBeGreaterThan(0.16);
    expect(kofi / 5000).toBeLessThan(0.23);
  });

  it("asks plainly, with Ko-fi as a link that opens the page", () => {
    vi.spyOn(Math, "random").mockReturnValueOnce(0.5).mockReturnValueOnce(0.1);
    const tip = pickTip();
    expect(tip.id).toBe("kofi");
    expect(tip.text).toBe("Help I'm poor: {link}");
    expect(tip.link?.label).toBe("Ko-fi");
    expect(tip.link?.open).toBe(openKofi);
    expect(tip.icon).toBe("coffee");
  });
});
