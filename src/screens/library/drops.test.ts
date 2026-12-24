import { beforeEach, describe, expect, it, vi } from "vitest";

const fake = vi.hoisted(() => ({
  mods: [] as Array<{ id: string; enabled: boolean; character: string | null }>,
  profiles: [] as Array<{ id: number; name: string; active: boolean }>,
  set: [] as Array<{ profile: number; ids: string[]; on: boolean }>,
  turnedOn: [] as string[],
  published: [] as string[][],
  steps: [] as Array<{ undo: () => Promise<void> }>,
  target: null as null | { onDrop: (p: unknown, ids: string[]) => Promise<void> },
  waited: [] as string[][],
}));

vi.mock("../../lib/api", () => ({
  library: { list: async () => fake.mods },
  profiles: {
    list: async () => fake.profiles,
    members: async () => [],
    setMods: async (profile: number, ids: string[], on: boolean) => {
      fake.set.push({ profile, ids, on });
      // the mods of the profile in use turn on and off with it
      return { change: { changed: fake.profiles.find((p) => p.id === profile)?.active ? ids.map((id) => ({ id, enabled: on })) : [], removed: [], notes: [] } };
    },
  },
  errorText: (e: unknown) => String(e),
  fileUrl: (p: string | null) => p,
}));
// the hooks run outside a component here: each keeps what it is given
vi.mock("react", () => ({ useCallback: (f: unknown) => f, useRef: (v: unknown) => ({ current: v }) }));
vi.mock("../../lib/adult", () => ({ adultView: (m: { nsfw: boolean }) => (m.nsfw ? "blur" : "show") }));
vi.mock("./Preview", () => ({ modAdult: (m: unknown) => m }));
vi.mock("../../lib/history", () => ({ record: (op: (typeof fake.steps)[number]) => { fake.steps.push(op); return op; } }));
vi.mock("../../lib/i18n", () => ({ t: (s: string) => s, tn: (_: number, one: string) => one }));
vi.mock("../../ui/dnd", () => ({ useDragSource: (get: unknown) => get, useDropTarget: (o: typeof fake.target) => { fake.target = o; return { ref: () => {}, over: false }; } }));
vi.mock("../../ui/toast", () => ({ toast: () => 1 }));
vi.mock("../profiles/data", () => ({ profilesChanged: () => {} }));
vi.mock("../settings/automatic", () => ({}));
vi.mock("./actions", () => ({ modsName: () => "", patchMods: async () => true, trashMods: async () => {}, warmProfiles: () => {}, cachedProfiles: () => null }));
vi.mock("./afterInstall", () => ({ takeInstallNote: async (ids: string[]) => { fake.waited.push(ids); return null; } }));
vi.mock("./data", () => ({ changeStates: async (_: string, __: string, ons: string[]) => { fake.turnedOn.push(...ons); }, undoToast: () => {}, stillHere: async (_: string, l: unknown[]) => l,
  publish: (_: string, c: { changed: Array<{ id: string }> }) => { fake.published.push(c.changed.map((m) => m.id)); } }));
vi.mock("./menus", () => ({ knownMod: () => undefined }));

import { dropInProfile, useModsDrag, useProfileDrop } from "./drops";
import type { ModEntry, Profile } from "../../lib/api";

describe("a mod dropped on a profile", () => {
  const dropped = { id: 1, name: "Main", active: true } as Profile;
  beforeEach(() => { fake.mods = [{ id: "a", enabled: false, character: null }]; fake.set = []; fake.turnedOn = []; fake.published = []; fake.steps = []; });

  it("turns on when the profile is in use", async () => {
    fake.profiles = [{ id: 1, name: "Main", active: true }, { id: 2, name: "Other", active: false }];
    await dropInProfile("gi", dropped, ["a"]);
    expect(fake.turnedOn).toEqual(["a"]);
    expect(fake.set).toEqual([]);
  });

  it("goes into that profile's list when another one came in use while the mod installed", async () => {
    fake.profiles = [{ id: 1, name: "Main", active: false }, { id: 2, name: "Other", active: true }];
    await dropInProfile("gi", dropped, ["a"]);
    expect(fake.set).toEqual([{ profile: 1, ids: ["a"], on: true }]);
    expect(fake.turnedOn).toEqual([]);
    expect(fake.published).toEqual([]);
    // Undo after its hotkey put it in use: the mod turns off, and Mods hears it
    fake.profiles = [{ id: 1, name: "Main", active: true }];
    await fake.steps[0]!.undo();
    expect(fake.published).toEqual([["a"]]);
  });
});

describe("the words of an install after a drop", () => {
  it("are waited for only when the drop installed the mods", async () => {
    fake.mods = [{ id: "a", enabled: true, character: null }];
    fake.profiles = [{ id: 1, name: "Main", active: true }];
    fake.waited = [];
    useProfileDrop("gi", { id: 1, name: "Main", active: true } as Profile);
    // a card dragged from a profile's page before Mods was ever opened: no screen knows the mod yet
    await fake.target!.onDrop({ kind: "mods", game: "gi", ids: ["a"] }, ["a"]);
    expect(fake.waited).toEqual([]);
    await fake.target!.onDrop({ kind: "gb", game: "gi", gbModId: 7, name: "x" }, ["b"]);
    // files from Explorer come as no ids
    await fake.target!.onDrop({ kind: "mods", game: "gi", ids: [] }, ["c"]);
    expect(fake.waited).toEqual([["b"], ["c"]]);
  });
});

describe("dragging mods from the grid", () => {
  it("leaves pictures the cards blur out of the ghost", () => {
    const mods = [{ id: "a", name: "A", preview: "a.png", nsfw: true }, { id: "b", name: "B", preview: "b.png", nsfw: false }] as ModEntry[];
    const drag = useModsDrag("gi", { current: mods }, { current: mods });
    drag.onPointerDownCapture({ target: { closest: () => ({ dataset: { mod: "a" } }) } } as never);
    const payload = (drag.ref as unknown as () => { ids: string[]; pictures: string[] })();
    expect(payload.ids).toEqual(["a", "b"]);
    expect(payload.pictures).toEqual(["b.png"]);
  });
});
