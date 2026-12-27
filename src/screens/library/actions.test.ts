import { beforeEach, describe, expect, it, vi } from "vitest";

const fake = vi.hoisted(() => ({
  readOnly: new Set<string>(),
  character: new Map<string, string>(),
  published: [] as string[][],
  steps: [] as Array<{ undo: () => Promise<void>; redo: () => Promise<void> }>,
  toasts: [] as string[],
  went: [] as unknown[],
}));

vi.mock("../../lib/api", () => ({
  library: {
    updateMeta: async (_: string, id: string, p: { character: string }) => {
      if (fake.readOnly.has(id)) throw new Error("Access is denied");
      fake.character.set(id, p.character);
      return { id, character: p.character };
    },
  },
  errorText: (e: Error) => e.message,
}));
vi.mock("../../ui/KeyEditor", () => ({}));
vi.mock("../../lib/gamebanana", () => ({ gbToolId: (url: string) => (url.includes("/tools/") ? 9 : null) }));
vi.mock("../../lib/fixes", () => ({}));
vi.mock("../../lib/history", () => ({ record: (op: (typeof fake.steps)[number]) => { fake.steps.push(op); return op; } }));
vi.mock("../../lib/store", () => ({ go: (to: unknown) => { fake.went.push(to); } }));
vi.mock("../../lib/here", () => ({}));
vi.mock("../../lib/outfits", () => ({ USUAL_LOOK: "usual" }));
vi.mock("../../lib/theme", () => ({ layoutPick: () => ({}) }));
vi.mock("../../ui/toast", () => ({ toast: (text: string) => { fake.toasts.push(text); return 1; } }));
vi.mock("../../lib/toastGo", () => ({}));
vi.mock("../profiles/data", () => ({}));
vi.mock("./data", () => ({ publish: (_: string, c: { changed: Array<{ id: string }> }) => { fake.published.push(c.changed.map((m) => m.id)); } }));
vi.mock("../ingame/data", () => ({}));
vi.mock("./Preview", () => ({}));
vi.mock("./overlap", () => ({}));
vi.mock("../../lib/notes", () => ({}));
vi.mock("../../lib/i18n", () => ({ t: (s: string) => s, tn: (_: number, one: string) => one }));
vi.mock("../browse/cardQueue", () => ({}));

import { openModPage, patchMods } from "./actions";
import type { ModEntry } from "../../lib/api";

const mods = ["a", "b", "c"].map((id) => ({ id, name: id, character: "Ellen" }) as ModEntry);
const toBelle = () => patchMods("zzz", mods, () => ({ character: "Belle" }), "Set 3 mods to Belle", "Changed");

describe("a mod's page", () => {
  it("opens in gachamod, never on the website", () => {
    const of = (url: string) => ({ source: { modId: 581562, url } }) as ModEntry;
    openModPage(of("https://gamebanana.com/mods/581562"));
    openModPage(of("https://gamebanana.com/tools/9"));
    openModPage({} as ModEntry);
    expect(fake.went).toEqual([{ view: "browse", modId: 581562 }, { view: "browse", toolId: 9 }]);
  });
});

describe("changing several mods at once", () => {
  beforeEach(() => {
    fake.readOnly.clear(); fake.published = []; fake.steps = []; fake.toasts = [];
    fake.character = new Map(mods.map((m) => [m.id, "Ellen"]));
  });

  it("shows and can undo the ones changed before one that can't change", async () => {
    fake.readOnly.add("c");
    expect(await toBelle()).toBe(false);
    expect(fake.toasts).toEqual(["Access is denied"]);
    expect(fake.published).toEqual([["a", "b"]]);
    expect(fake.steps.length).toBe(1);
    await fake.steps[0]!.undo();
    expect([...fake.character.values()]).toEqual(["Ellen", "Ellen", "Ellen"]);
  });

  it("records nothing when none could change", async () => {
    fake.readOnly.add("a");
    expect(await toBelle()).toBe(false);
    expect(fake.published).toEqual([]);
    expect(fake.steps).toEqual([]);
  });

  it("is one step when all of them change", async () => {
    expect(await toBelle()).toBe(true);
    expect(fake.published).toEqual([["a", "b", "c"]]);
    expect(fake.steps.length).toBe(1);
  });
});
