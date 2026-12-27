// "Turn all on" of a batch, and what a batch's heading counts, against the demo backend.
import { beforeAll, describe, expect, it, vi } from "vitest";
import type { ModEntry, QueueItem } from "../../lib/api";

const kept = new Map<string, string>();
vi.stubGlobal("localStorage", { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => { kept.set(k, v); }, removeItem: (k: string) => { kept.delete(k); } });
const fetch = async () => { throw new Error("no network in tests"); };
vi.stubGlobal("fetch", fetch);
vi.stubGlobal("window", Object.assign(new EventTarget(), { location: { hash: "", search: "", pathname: "/" }, setTimeout, clearTimeout, fetch, matchMedia: () => ({ matches: false, addEventListener: () => {} }) }));
const said = vi.hoisted(() => [] as string[]);
vi.mock("../../ui/toast", async (real) => ({ ...await real<object>(), toast: (text: string) => said.push(text), retoast: () => true, dismissToast: () => {} }));
vi.mock("../../lib/demo/db", async (real) => ({ ...await real<object>(), demoWait: async () => {}, demoCount: async () => {} }));

const { createElement } = await import("react");
const { renderToStaticMarkup } = await import("react-dom/server");
const { installDemo } = await import("../../lib/demo");
const { library } = await import("../../lib/api");
const { BatchHead, batches, setNewest, twins } = await import("./Batches");

const all = async () => new Map((await library.list("zzz")).map((m) => [m.id, m]));
const row = (id: number, more: object) => ({ id, addedAt: 100, finishedAt: 200, req: { game: "zzz", gbModId: id, fileId: id, url: "", fileName: "a.zip", size: 1, meta: { name: `Mod ${id}` } }, ...more }) as QueueItem;

describe("a batch of downloads", () => {
  beforeAll(() => installDemo());

  it("turns on the newest skin of each character, and what changes other parts", async () => {
    const list = [...(await all()).values()].filter((m) => m.character && !m.parent);
    const ellen = list.filter((m) => m.character === "Ellen Joe" && !/\b(hair|recolou?r|bottom|top|weapon)\b/i.test(m.name)).slice(0, 3), other = list.find((m) => m.character !== "Ellen Joe")!;
    expect(ellen.length).toBe(3);
    const batch: ModEntry[] = [...ellen, other];
    const on = async () => { const now = await all(); return batch.filter((m) => now.get(m.id)!.enabled).map((m) => m.name); };
    await setNewest(batch, await all());
    expect(await on()).toEqual([ellen[0]!.name, other.name]);
    // again: nothing goes to an older one, and the press says why
    const now = await all();
    said.length = 0;
    await setNewest(batch.map((m) => now.get(m.id)!), now);
    expect(await on()).toEqual([ellen[0]!.name, other.name]);
    expect(said).toEqual(["The newest mod for each character is on already"]);
  });

  describe("with several rows of one mod", () => {
    const mod = (fileId: number, fileName: string, installedAt: number, more: Partial<ModEntry> = {}) => ({ id: "m", game: "zzz", name: "Caesar", enabled: true, installedAt, source: { modId: 7, fileId, fileName }, ...more }) as unknown as ModEntry;
    const file = (id: number, fileId: number, fileName: string, finishedAt: number, replaces?: string) => row(id, { state: "done", modIds: ["m"], finishedAt, req: { game: "zzz", gbModId: 7, fileId, url: "", fileName, size: 1, meta: { name: "Caesar", replaces } } });
    const outfit = file(1, 1, "outfit.zip", 200), weapons = file(2, 2, "weapons.zip", 300, "m"), of = (m: ModEntry, rows: QueueItem[]) => [...twins(rows, new Map([["m", m]])).values()];
    const none = { by: null, again: false, idle: false };

    it("counts it once, and says which file is gone", () => {
      const m = mod(2, "weapons.zip", 299);
      const head = renderToStaticMarkup(createElement(BatchHead, { items: [outfit, weapons], all: new Map([["m", m]]), onClear: () => {} }));
      expect(head).toContain("2 downloads · 1 mod, 1 on");
      expect(of(m, [outfit, weapons])).toEqual([{ file: "outfit.zip", by: "weapons.zip", again: false, idle: true }, { ...none, file: "weapons.zip" }]);
      // alone in the list it still says so
      expect(of(m, [outfit])).toEqual([{ file: null, by: "weapons.zip", again: false, idle: true }]);
    });
    it("knows that Undo gave the first one back", () => {
      expect(of(mod(1, "outfit.zip", 199), [outfit, weapons])).toEqual([{ ...none, file: "outfit.zip" }, { file: "weapons.zip", by: "outfit.zip", again: false, idle: true }]);
    });
    it("doesn't take a patch for the mod's file, nor the same file twice for another one", () => {
      expect(of(mod(1, "outfit.zip", 199), [outfit, file(3, 3, "patch.zip", 210)])).toEqual([{ ...none, file: "outfit.zip" }, { ...none, file: "patch.zip", idle: true }]);
      expect(of(mod(1, "outfit.zip", 399), [outfit, file(4, 1, "outfit.zip", 400)])).toEqual([{ file: "outfit.zip", by: null, again: true, idle: true }, { ...none, file: "outfit.zip" }]);
    });
  });

  it("puts the newest row first, also when two finish in one second", () => {
    expect(batches([row(1, { state: "done", modIds: [] }), row(2, { state: "done", modIds: [] })]).map((b) => b.map((i) => i.id))).toEqual([[2, 1]]);
  });

  it("counts a download kept for its game as waiting, not as failed", () => {
    const head = (items: QueueItem[]) => renderToStaticMarkup(createElement(BatchHead, { items, all: new Map(), onClear: () => {}, onRetry: () => {} }));
    const keptRow = (id: number) => row(id, { state: "failed", message: "Zenless Zone Zero has no mod loader folder yet. Settings, Games installs the mod loader or finds the folder" });
    const two = head([keptRow(1), keptRow(2)]);
    expect(two).toContain("2 downloads · 2 waiting");
    expect(two).not.toMatch(/failed|Retry/);
    expect(head([keptRow(1), row(2, { state: "failed", message: "Cancelled" })])).toContain("2 downloads · 1 waiting · 1 failed");
  });
});
