import { beforeEach, describe, expect, it, vi } from "vitest";

const backend = vi.hoisted(() => {
  const saved = new Map<string, string>();
  const writes: Array<[string, string]> = [];
  let fail = false;
  return {
    saved, writes,
    failNext: () => { fail = true; },
    get: async (k: string) => saved.get(k) ?? null,
    set: async (k: string, v: string) => {
      if (fail) { fail = false; throw new Error("disk full"); }
      writes.push([k, v]);
      saved.set(k, v);
    },
  };
});
vi.mock("./api", () => ({ settings: { get: backend.get, set: backend.set } }));
vi.mock("./history", () => ({ record: () => ({}) }));
vi.mock("./store", () => ({ go: () => {} }));
vi.mock("./where", () => ({ place: () => ({}), settingPlace: () => ({}) }));
vi.mock("./i18n", () => ({ t: (s: string) => s }));

import { pref, reloadPrefs } from "./prefs";

const bool = (key: string) => pref<boolean>(key, false, (r) => (r === "1" ? true : r === "0" ? false : undefined), (v) => (v ? "1" : "0"));
const writesTo = (key: string) => backend.writes.filter(([k]) => k === key).map(([, v]) => v);

describe("pref saving", () => {
  beforeEach(() => { backend.writes.length = 0; });

  it("writes nothing when the saved value is set again", async () => {
    backend.saved.set("t.same", "1");
    const p = bool("t.same");
    await p.ready;
    expect(p.get()).toBe(true);
    await p.set(true);
    expect(writesTo("t.same")).toEqual([]);
  });

  it("writes a change once, then not again for the same value", async () => {
    const p = bool("t.change");
    await p.ready;
    await p.set(true);
    await p.set(true);
    await p.set(false);
    await p.set(false);
    expect(writesTo("t.change")).toEqual(["1", "0"]);
  });

  it("tries again after a write that failed", async () => {
    const p = bool("t.fail");
    await p.ready;
    backend.failNext();
    await expect(p.set(true)).rejects.toThrow("disk full");
    await p.set(true);
    expect(writesTo("t.fail")).toEqual(["1"]);
  });

  it("writes the fallback when nothing was saved", async () => {
    const p = bool("t.unsaved");
    await p.ready;
    await p.set(false);
    expect(writesTo("t.unsaved")).toEqual(["0"]);
  });
});

describe("reloading prefs", () => {
  it("shows a value a settings import wrote, and saves the old one again when picked", async () => {
    const p = bool("t.import");
    await p.ready;
    await p.set(true);
    // an import writes behind the pref's back
    backend.saved.set("t.import", "0");
    await reloadPrefs();
    expect(p.get()).toBe(false);
    backend.writes.length = 0;
    await p.set(true);
    expect(writesTo("t.import")).toEqual(["1"]);
  });

  it("goes back to the fallback when an import cleared the value", async () => {
    const p = bool("t.cleared");
    await p.set(true);
    backend.saved.delete("t.cleared");
    await reloadPrefs();
    expect(p.get()).toBe(false);
  });
});
